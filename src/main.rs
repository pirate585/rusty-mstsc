#![windows_subsystem = "windows"]
use std::cell::RefCell;
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Security::Credentials::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Variant::*;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetKeyState, SetFocus, VK_A, VK_CONTROL, VK_MENU};
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLSIDS: [&str; 3] = [
    "{A0C63C30-F08D-4AB4-907C-34905D770C7D}", // v10
    "{7CACBD7B-0D99-468F-AC33-22E4E0A6C1D8}", // v9
    "{7584C670-2274-4EFB-B00B-D6AABA6D3850}", // v6+
];
const IID_NONSCRIPTABLE: u128 = 0x2F079C4C_87B2_4AFD_97AB_20CDB43038AE;
const IID_EVENTS: u128 = 0x336D5562_EFA8_482E_8CB3_C5C0FC7A7DB6;

const WM_RDP_EVENT: u32 = WM_APP + 1;
const WM_SESS_CLOSE: u32 = WM_APP + 2;
const WM_UPDATE_AVAIL: u32 = WM_APP + 3;
const WM_UPDATE_READY: u32 = WM_APP + 4;
const WM_UPDATE_FAIL: u32 = WM_APP + 5;

// control ids
const ID_TAB: isize = 300;
const ID_STATUS: isize = 301;
const ID_CONNECT: isize = 302;
const ID_H1: isize = 303;
const ID_H2: isize = 304;
const ID_LINK: isize = 305;
const GITHUB_URL: &str = "https://github.com/pirate585/rusty-mstsc";
const DEFAULT_UPDATE_SRC: &str = "pirate585/rusty-mstsc";
const ID_SERVER: isize = 1;
const ID_USER: isize = 2;
const ID_PASS: isize = 3;
const ID_SAVE: isize = 4;
const ID_SAVEAS: isize = 5;
const ID_OPEN: isize = 6;
const ID_SLIDER: isize = 7;
const ID_SIZELBL: isize = 8;
const ID_MON: isize = 9;
const ID_COLOR: isize = 10;
const ID_BAR: isize = 11;
const ID_AUDIO: isize = 12;
const ID_KEYB: isize = 13;
const ID_PRINT: isize = 14;
const ID_CLIP: isize = 15;
const ID_DRIVES: isize = 16;
const ID_SMART: isize = 17;
const ID_PERF: isize = 18;
const ID_F0: isize = 20; // 6 feature checks: 20..25 (bg,font,comp,drag,anim,theme)
const ID_BMP: isize = 26;
const ID_RECON: isize = 27;
const ID_AUTH: isize = 28;
const ID_GWSET: isize = 29;
const ID_SAVECRED: isize = 33;
const ID_CREDEDIT: isize = 34;
const ID_CREDDEL: isize = 35;
const ID_MIC: isize = 36;
const ID_WEBAUTHN: isize = 37;
const ID_CREDLBL: isize = 38;
const IID_NONSCRIPTABLE5: u128 = 0x4F6996D5_D7B1_412C_B0FF_063718566907;
const TIMER_RESIZE: usize = 1;
// gateway dialog ids
const D_AUTO: isize = 401;
const D_USE: isize = 402;
const D_NONE: isize = 403;
const D_HOST: isize = 404;
const D_LOGON: isize = 405;
const D_TOKEN: isize = 406;
const D_BYPASS: isize = 407;
const D_SHARE: isize = 408;
const D_USERLBL: isize = 410;
const CREDSRC: [i32; 4] = [4, 0, 1, 5]; // allow-later, password, smartcard, access token(cookie)

const RES: [(i32, i32); 8] = [(640, 480), (800, 600), (1024, 768), (1280, 720), (1280, 1024), (1366, 768), (1600, 900), (1920, 1080)];
const PRESETS: [[bool; 6]; 7] = [
    [true, true, true, true, true, true],
    [false, false, false, false, false, false],
    [false, true, false, false, false, false],
    [false, true, true, false, false, true],
    [false, true, true, true, false, true],
    [true, true, true, true, true, true],
    [true, true, true, true, true, true],
];
const NETTYPE: [i32; 7] = [7, 1, 2, 3, 4, 5, 6];
const BPP: [i32; 4] = [15, 16, 24, 32];

// ================= raw VARIANT helpers =================
trait ToV { unsafe fn to_v(self) -> VARIANT; }
impl ToV for i32 {
    unsafe fn to_v(self) -> VARIANT {
        let mut x: VARIANT = std::mem::zeroed();
        (*x.Anonymous.Anonymous).vt = VT_I4;
        (*x.Anonymous.Anonymous).Anonymous.lVal = self;
        x
    }
}
impl ToV for bool {
    unsafe fn to_v(self) -> VARIANT {
        let mut x: VARIANT = std::mem::zeroed();
        (*x.Anonymous.Anonymous).vt = VT_BOOL;
        (*x.Anonymous.Anonymous).Anonymous.boolVal = VARIANT_BOOL(if self { -1 } else { 0 });
        x
    }
}
impl ToV for BSTR {
    unsafe fn to_v(self) -> VARIANT {
        let mut x: VARIANT = std::mem::zeroed();
        (*x.Anonymous.Anonymous).vt = VT_BSTR;
        (*x.Anonymous.Anonymous).Anonymous.bstrVal = std::mem::ManuallyDrop::new(self);
        x
    }
}
unsafe fn vget_i32(v: &VARIANT) -> Option<i32> {
    let a = &*v.Anonymous.Anonymous;
    if a.vt == VT_I4 { Some(a.Anonymous.lVal) }
    else if a.vt == VT_I2 { Some(a.Anonymous.iVal as i32) }
    else if a.vt == VT_BOOL { Some(a.Anonymous.boolVal.0 as i32) }
    else { None }
}
unsafe fn vget_disp(v: &VARIANT) -> Option<IDispatch> {
    let a = &*v.Anonymous.Anonymous;
    if a.vt == VT_DISPATCH { (*a.Anonymous.pdispVal).clone() } else { None }
}

// ================= late-bound IDispatch helper =================
#[derive(Clone)]
struct Disp(IDispatch);
impl Disp {
    unsafe fn invoke(&self, name: &str, flags: DISPATCH_FLAGS, args: &mut [VARIANT]) -> Result<VARIANT> {
        let w: Vec<u16> = name.encode_utf16().chain(Some(0)).collect();
        let mut id = 0i32;
        self.0.GetIDsOfNames(&GUID::zeroed(), &PCWSTR(w.as_ptr()), 1, 0x0409, &mut id)?;
        args.reverse();
        let mut put = -3i32; // DISPID_PROPERTYPUT
        let is_put = flags == DISPATCH_PROPERTYPUT;
        let dp = DISPPARAMS {
            rgvarg: if args.is_empty() { std::ptr::null_mut() } else { args.as_mut_ptr() },
            cArgs: args.len() as u32,
            rgdispidNamedArgs: if is_put { &mut put } else { std::ptr::null_mut() },
            cNamedArgs: if is_put { 1 } else { 0 },
        };
        let mut res: VARIANT = std::mem::zeroed();
        let r = self.0.Invoke(id, &GUID::zeroed(), 0x0409, flags, &dp, Some(&mut res), None, None);
        for a in args.iter_mut() { let _ = VariantClear(a); }
        r?;
        Ok(res)
    }
    unsafe fn put(&self, n: &str, v: impl ToV) -> bool {
        self.invoke(n, DISPATCH_PROPERTYPUT, &mut [v.to_v()]).is_ok()
    }
    unsafe fn get_i32(&self, n: &str) -> i32 {
        self.invoke(n, DISPATCH_PROPERTYGET, &mut []).ok().and_then(|v| vget_i32(&v)).unwrap_or(0)
    }
    unsafe fn child(&self, n: &str) -> Option<Disp> {
        let v = self.invoke(n, DISPATCH_PROPERTYGET, &mut []).ok()?;
        vget_disp(&v).map(Disp)
    }
    unsafe fn call(&self, n: &str) -> Result<VARIANT> {
        self.invoke(n, DISPATCH_METHOD, &mut [])
    }
    // newest versioned interface first: AdvancedSettings9 .. AdvancedSettings2, AdvancedSettings.
    // IDispatch on the base interface does not expose later members.
    unsafe fn newest(&self, base: &str, max: u32) -> Option<Disp> {
        for n in (2..=max).rev() {
            if let Some(d) = self.child(&format!("{base}{n}")) { return Some(d); }
        }
        self.child(base)
    }
    unsafe fn set(&self, n: &'static str, v: impl ToV, failed: &mut Vec<&'static str>) {
        if !self.put(n, v) { failed.push(n); }
    }
    // IMsRdpClientNonScriptable5::put_UseMultimon, vtable slot 53
    // (IUnknown 3 + NonScriptable 10 + 2 (v1) + 2 (v2) + 20 (v3) + 16 (v4))
    unsafe fn set_multimon(&self, on: bool) -> bool {
        let mut p: *mut c_void = std::ptr::null_mut();
        if self.0.query(&GUID::from_u128(IID_NONSCRIPTABLE5), &mut p).is_err() || p.is_null() { return false; }
        let unk = IUnknown::from_raw(p);
        let vt = *(p as *mut *const usize);
        let f: unsafe extern "system" fn(*mut c_void, VARIANT_BOOL) -> HRESULT = std::mem::transmute(*vt.add(53));
        let ok = f(p, VARIANT_BOOL(if on { -1 } else { 0 })).is_ok();
        drop(unk);
        ok
    }
    // target-host password: IMsRdpClientNonScriptable::put_ClearTextPassword (vtable slot 3)
    unsafe fn set_password(&self, pw: &str) -> bool {
        let mut p: *mut c_void = std::ptr::null_mut();
        if self.0.query(&GUID::from_u128(IID_NONSCRIPTABLE), &mut p).is_err() || p.is_null() { return false; }
        let unk = IUnknown::from_raw(p);
        let vt = *(p as *mut *const usize);
        let f: unsafe extern "system" fn(*mut c_void, *const u16) -> HRESULT = std::mem::transmute(*vt.add(3));
        let b = BSTR::from(pw);
        let ok = f(p, b.as_ptr()).is_ok();
        drop(unk);
        ok
    }
}

// ================= event sink (dispinterface IMsTscAxEvents) =================
#[implement(IDispatch)]
struct Sink { hwnd: isize, sid: u32 }
impl IDispatch_Impl for Sink_Impl {
    fn GetTypeInfoCount(&self) -> Result<u32> { Ok(0) }
    fn GetTypeInfo(&self, _: u32, _: u32) -> Result<ITypeInfo> { Err(E_NOTIMPL.into()) }
    fn GetIDsOfNames(&self, _: *const GUID, _: *const PCWSTR, _: u32, _: u32, _: *mut i32) -> Result<()> { Err(E_NOTIMPL.into()) }
    fn Invoke(&self, id: i32, _: *const GUID, _: u32, _: DISPATCH_FLAGS, p: *const DISPPARAMS,
              _: *mut VARIANT, _: *mut EXCEPINFO, _: *mut u32) -> Result<()> {
        unsafe {
            // 1 Connecting, 2 Connected, 3 LoginComplete, 4 Disconnected(reason), 10 FatalError, 11 Warning
            let mut arg = 0i32;
            if !p.is_null() && (*p).cArgs >= 1 && !(*p).rgvarg.is_null() {
                arg = vget_i32(&*(*p).rgvarg).unwrap_or(0);
            }
            let _ = PostMessageW(Some(HWND(self.hwnd as *mut c_void)), WM_RDP_EVENT,
                WPARAM(((self.sid as usize) << 16) | (id as usize & 0xffff)), LPARAM(arg as isize));
        }
        Ok(())
    }
}

fn reason_text(c: i32) -> String {
    match c {
        0 => "no error".into(),
        1 => "disconnected locally".into(),
        2 => "logged off by user".into(),
        3 => "disconnected by server".into(),
        260 => "DNS lookup failed".into(),
        264 => "connection timed out".into(),
        516 => "unable to connect to remote computer".into(),
        520 => "host not found".into(),
        772 => "socket send failed".into(),
        1288 => "internal error (DNS)".into(),
        2308 => "socket closed".into(),
        2823 => "account locked out / logon restriction".into(),
        2825 => "NLA required, authentication failed".into(),
        3335 => "requires NLA, check credentials".into(),
        n => format!("code {n}"),
    }
}

// ================= state, config =================
#[derive(Default, Clone)]
struct Hist { server: String, user: String, gw: String }
// RD Gateway settings. mode: 0 auto-detect, 1 use these settings, 2 do not use
#[derive(Clone)]
struct GwCfg { mode: u8, host: String, logon: i32, bypass: bool, token: String, share: bool }
impl Default for GwCfg {
    fn default() -> Self { GwCfg { mode: 2, host: String::new(), logon: 0, bypass: false, token: String::new(), share: false } }
}

struct Session {
    id: u32,
    win: HWND,
    rdp: Disp,
    cp: Option<IConnectionPoint>,
    cookie: u32,
    server: String,
    dynres: bool,       // false with multimon
    last: (i32, i32),   // size last sent to the server
    retries: u8,
}

struct State {
    main: HWND,
    panels: Vec<HWND>,
    sessions: Vec<Session>,
    next_id: u32,
    hist: Vec<Hist>,
    cur_file: Option<String>,
    gw: GwCfg,
    sign: String,
    update: String,
    ui: String,          // last-used Display / Local Resources / Experience / Advanced settings
	tried: String,       // version we last asked to install (stops update loops)
    no_persist: bool,    // settings came from a .rdp file or /f: don't overwrite last-used
    admin: bool,
    temps: Vec<(std::path::PathBuf, std::time::Instant)>,
    fonts: (HFONT, HFONT, HFONT),
}
thread_local! {
    static ST: RefCell<State> = RefCell::new(State {
        main: HWND::default(), panels: vec![], sessions: vec![], next_id: 1,
        hist: vec![], cur_file: None, gw: GwCfg::default(), sign: String::new(), update: String::new(),
        ui: String::new(), no_persist: false, admin: false, temps: vec![], tried: String::new(),
        fonts: (HFONT::default(), HFONT::default(), HFONT::default()) });
}

// ================= DPI / system paths =================
static DPI: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(96);
fn dpi() -> i32 { DPI.load(std::sync::atomic::Ordering::Relaxed) }
fn sc(v: i32) -> i32 { v * dpi() / 96 }

// full System32 path: no lookup in the app folder
fn sys_exe(name: &str) -> std::path::PathBuf {
    let mut b = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(Some(&mut b)) } as usize;
    let dir = if n == 0 || n >= b.len() { "C:\\Windows\\System32".into() } else { String::from_utf16_lossy(&b[..n]) };
    std::path::Path::new(&dir).join(name)
}

fn cfg_path() -> std::path::PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let d = std::path::Path::new(&base).join("rusty-mstsc");
    let _ = std::fs::create_dir_all(&d);
    d.join("config.txt")
}
fn cfg_load() {
    let Ok(s) = std::fs::read_to_string(cfg_path()) else { return };
    ST.with(|st| {
        let mut st = st.borrow_mut();
        for l in s.lines() {
            let Some((k, v)) = l.split_once('=') else { continue };
            let f: Vec<&str> = v.split('|').collect();
            let g = |i: usize| f.get(i).unwrap_or(&"").to_string();
            match k {
                "hist" => st.hist.push(Hist { server: g(0), user: g(1), gw: g(2) }),
                "sign" => st.sign = g(0).trim().to_string(),
                "update" => st.update = g(0).trim().to_string(),
                "ui" => st.ui = g(0).trim().to_string(),
                "tried" => st.tried = g(0).trim().to_string(),
                "gw" => st.gw = GwCfg {
                    mode: g(0).parse().unwrap_or(2),
                    host: g(1),
                    logon: g(2).parse::<i32>().unwrap_or(0).clamp(0, 3),
                    bypass: g(3) == "1",
                    share: g(4) == "1",
                    token: unsafe { dpapi_unhex(&g(5)) }.unwrap_or_default(),
                },
                _ => {}
            }
        }
    });
}
fn cfg_save() {
    let s = ST.with(|st| {
        let st = st.borrow();
        let mut o = String::from("# hist=server|user|gateway\n");
        for h in &st.hist { o += &format!("hist={}|{}|{}\n", h.server, h.user, h.gw); }
        if !st.update.is_empty() { o += &format!("update={}\n", st.update); }
        if !st.sign.is_empty() { o += &format!("sign={}\n", st.sign); }
        if !st.ui.is_empty() { o += &format!("ui={}\n", st.ui); }
        if !st.tried.is_empty() { o += &format!("tried={}\n", st.tried); }
        // last RD Gateway settings; token is DPAPI-encrypted (current Windows user only)
        let g = &st.gw;
        let tok = if g.token.is_empty() { String::new() } else { unsafe { dpapi_hex(&g.token) }.unwrap_or_default() };
        o += &format!("gw={}|{}|{}|{}|{}|{}\n", g.mode, g.host, g.logon, g.bypass as i32, g.share as i32, tok);
        o
    });
    let _ = std::fs::write(cfg_path(), s);
}
// ================= UI helpers =================
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }

unsafe fn ctl(h: HWND, id: isize) -> HWND {
    if let Ok(c) = GetDlgItem(Some(h), id as i32) { return c; }
    let panels = ST.with(|s| s.borrow().panels.clone());
    for p in panels { if let Ok(c) = GetDlgItem(Some(p), id as i32) { return c; } }
    HWND::default()
}
unsafe fn text(h: HWND, id: isize) -> String {
    let mut b = [0u16; 4096]; // JWTs are long
    let n = GetWindowTextW(ctl(h, id), &mut b);
    String::from_utf16_lossy(&b[..n as usize])
}
unsafe fn set_text(h: HWND, id: isize, s: &str) { let _ = SetWindowTextW(ctl(h, id), &HSTRING::from(s)); }
unsafe fn checked(h: HWND, id: isize) -> bool { SendMessageW(ctl(h, id), BM_GETCHECK, None, None).0 == 1 }
unsafe fn set_check(h: HWND, id: isize, on: bool) {
    SendMessageW(ctl(h, id), BM_SETCHECK, Some(WPARAM(on as usize)), None);
}
unsafe fn set_status(h: HWND, s: &str) { set_text(h, ID_STATUS, s); }
unsafe fn csel(h: HWND, id: isize) -> i32 { SendMessageW(ctl(h, id), CB_GETCURSEL, None, None).0 as i32 }
unsafe fn set_csel(h: HWND, id: isize, i: i32) { SendMessageW(ctl(h, id), CB_SETCURSEL, Some(WPARAM(i as usize)), None); }
unsafe fn slider(h: HWND) -> i32 { SendMessageW(ctl(h, ID_SLIDER), 0x400, None, None).0 as i32 }

// Ctrl+A = select all in any edit box (incl. the edit inside the Computer combo).
// true = handled; skip TranslateMessage so no WM_CHAR beep. Alt excluded: AltGr sends Ctrl+Alt.
unsafe fn select_all_key(msg: &MSG) -> bool {
    if msg.message != WM_KEYDOWN || msg.wParam.0 != VK_A.0 as usize { return false; }
    if GetKeyState(VK_CONTROL.0 as i32) >= 0 || GetKeyState(VK_MENU.0 as i32) < 0 { return false; }
    let mut cls = [0u16; 16];
    let n = GetClassNameW(msg.hwnd, &mut cls) as usize;
    if !String::from_utf16_lossy(&cls[..n]).eq_ignore_ascii_case("Edit") { return false; }
    SendMessageW(msg.hwnd, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
    true
}

unsafe fn mk(parent: HWND, cls: &str, txt: &str, style: u32, x: i32, y: i32, w: i32, h: i32, id: isize) -> HWND {
    let hi = GetModuleHandleW(None).unwrap();
    let edge = cls == "EDIT" || cls == "COMBOBOX";
    let c = CreateWindowExW(
        if edge && cls == "EDIT" { WS_EX_CLIENTEDGE } else { WINDOW_EX_STYLE(0) },
        &HSTRING::from(cls), &HSTRING::from(txt),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style),
        sc(x), sc(y), sc(w), sc(h), Some(parent), Some(HMENU(id as *mut _)), Some(hi.into()), None,
    ).unwrap();
    SendMessageW(c, WM_SETFONT, Some(WPARAM(ST.with(|s| s.borrow().fonts.2).0 as usize)), Some(LPARAM(1)));
    c
}
unsafe fn combo_fill(c: HWND, items: &[&str], sel: usize) {
    for it in items {
        let w = wide(it);
        SendMessageW(c, CB_ADDSTRING, None, Some(LPARAM(w.as_ptr() as isize)));
    }
    SendMessageW(c, CB_SETCURSEL, Some(WPARAM(sel)), None);
}

// panel window: white page that hosts a tab's controls, forwards notifications to main
unsafe extern "system" fn panel_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_COMMAND | WM_HSCROLL => {
            let p = GetParent(h).unwrap_or_default();
            SendMessageW(p, m, Some(w), Some(l))
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let _ = SetBkMode(HDC(w.0 as *mut c_void), TRANSPARENT);
            LRESULT(GetSysColorBrush(COLOR_WINDOW).0 as isize)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

const PX: i32 = 12;
const PY: i32 = 112;
const PW: i32 = 384;
const PH: i32 = 332;

unsafe fn create_controls(h: HWND) {
    let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_TAB_CLASSES | ICC_BAR_CLASSES | ICC_LINK_CLASS,
    });
    let hi = GetModuleHandleW(None).unwrap();
    let pc = WNDCLASSW {
        lpfnWndProc: Some(panel_proc), hInstance: hi.into(), lpszClassName: w!("RmPanel"),
        hbrBackground: GetSysColorBrush(COLOR_WINDOW), ..Default::default()
    };
    RegisterClassW(&pc);

    // banner
    let f1 = CreateFontW(-sc(18), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
    let f2 = CreateFontW(-sc(28), 0, 0, 0, 700, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
    let f3 = CreateFontW(-sc(11), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, DEFAULT_QUALITY, 0, w!("MS Shell Dlg 2"));
    ST.with(|s| s.borrow_mut().fonts = (f1, f2, f3));
    let a = mk(h, "STATIC", "Remote Desktop", 0, 20, 10, 370, 24, ID_H1);
    let b = mk(h, "STATIC", "rusty-mstsc", 0, 20, 34, 370, 40, ID_H2);
    SendMessageW(a, WM_SETFONT, Some(WPARAM(f1.0 as usize)), Some(LPARAM(1)));
    SendMessageW(b, WM_SETFONT, Some(WPARAM(f2.0 as usize)), Some(LPARAM(1)));

    // tab control
    let tab = mk(h, "SysTabControl32", "", (WS_CLIPSIBLINGS | WS_TABSTOP).0, 6, 84, 396, 368, ID_TAB);
    for (i, t) in ["General", "Display", "Local Resources", "Experience", "Advanced"].iter().enumerate() {
        let mut w = wide(t);
        let item = TCITEMW { mask: TCIF_TEXT, pszText: PWSTR(w.as_mut_ptr()), ..Default::default() };
        SendMessageW(tab, TCM_INSERTITEMW, Some(WPARAM(i)), Some(LPARAM(&item as *const _ as isize)));
    }
    let mut panels = vec![];
    for _ in 0..5 {
        let p = CreateWindowExW(WS_EX_CONTROLPARENT, w!("RmPanel"), w!(""),
            WS_CHILD | WS_CLIPCHILDREN, sc(PX), sc(PY), sc(PW), sc(PH), Some(h), None, Some(hi.into()), None).unwrap();
        panels.push(p);
    }
    ST.with(|s| s.borrow_mut().panels = panels.clone());
    let (auto, pw, chk, grp, dl) = (0x80u32, 0x20u32, 3u32, 7u32, 3u32 | WS_VSCROLL.0);
    let t = WS_TABSTOP.0;

    // ---- General ----
    let p = panels[0];
    mk(p, "BUTTON", "Logon settings", grp, 8, 4, 364, 188, 0);
    mk(p, "STATIC", "Enter the name of the remote computer.", 0, 24, 22, 340, 18, 0);
    mk(p, "STATIC", "Computer:", 0, 24, 54, 70, 18, 0);
    mk(p, "COMBOBOX", "", 2 | 0x40 | WS_VSCROLL.0 | t, 100, 50, 262, 220, ID_SERVER);
    mk(p, "STATIC", "User name:", 0, 24, 84, 70, 18, 0);
    mk(p, "EDIT", "", auto | t, 100, 80, 262, 22, ID_USER);
    mk(p, "STATIC", "Password:", 0, 24, 114, 70, 18, 0);
    mk(p, "EDIT", "", auto | pw | t, 100, 110, 262, 22, ID_PASS);
    mk(p, "BUTTON", "Allow me to save credentials", chk | t, 24, 140, 200, 20, ID_SAVECRED);
    mk(p, "BUTTON", "Edit...", t, 232, 138, 62, 23, ID_CREDEDIT);
    mk(p, "BUTTON", "Delete", t, 300, 138, 62, 23, ID_CREDDEL);
    mk(p, "STATIC", "", 0, 24, 165, 340, 16, ID_CREDLBL);
    mk(p, "BUTTON", "Connection settings", grp, 8, 200, 364, 100, 0);
    mk(p, "STATIC", "Save the current connection settings to an RDP file or open a saved connection.", 0, 24, 220, 340, 34, 0);
    mk(p, "BUTTON", "Save", t, 24, 264, 100, 24, ID_SAVE);
    mk(p, "BUTTON", "Save As...", t, 134, 264, 100, 24, ID_SAVEAS);
    mk(p, "BUTTON", "Open...", t, 244, 264, 100, 24, ID_OPEN);

    // ---- Display ----
    let p = panels[1];
    mk(p, "BUTTON", "Display configuration", grp, 8, 4, 364, 150, 0);
    mk(p, "STATIC", "Choose the size of your remote desktop. Drag the slider all the way to the right to use the full screen.", 0, 24, 22, 340, 34, 0);
    mk(p, "STATIC", "Small", 0, 24, 66, 40, 18, 0);
    let sl = mk(p, "msctls_trackbar32", "", 1 | t, 66, 60, 230, 30, ID_SLIDER);
    SendMessageW(sl, 0x406, Some(WPARAM(1)), Some(LPARAM(8 << 16)));
    SendMessageW(sl, 0x405, Some(WPARAM(1)), Some(LPARAM(8)));
    mk(p, "STATIC", "Large", 0, 304, 66, 50, 18, 0);
    mk(p, "STATIC", "Full Screen", 1, 24, 94, 340, 18, ID_SIZELBL);
    mk(p, "BUTTON", "Use all my monitors for the remote session", chk | t, 24, 120, 330, 20, ID_MON);
    mk(p, "BUTTON", "Colors", grp, 8, 164, 364, 84, 0);
    mk(p, "STATIC", "Choose the color depth of the remote session.", 0, 24, 182, 340, 18, 0);
    let c = mk(p, "COMBOBOX", "", dl | t, 24, 206, 220, 120, ID_COLOR);
    combo_fill(c, &["High Color (15 bit)", "High Color (16 bit)", "True Color (24 bit)", "Highest Quality (32 bit)"], 3);
    mk(p, "BUTTON", "Display the connection bar when I use the full screen", chk | t, 8, 262, 360, 20, ID_BAR);
    set_check(h, ID_BAR, true);

    // ---- Local Resources ----
    let p = panels[2];
    mk(p, "BUTTON", "Remote audio", grp, 8, 4, 364, 78, 0);
    mk(p, "STATIC", "Configure remote audio settings.", 0, 24, 22, 340, 16, 0);
    let c = mk(p, "COMBOBOX", "", dl | t, 24, 44, 260, 120, ID_AUDIO);
    combo_fill(c, &["Play on this computer", "Play on remote computer", "Do not play"], 0);
    mk(p, "BUTTON", "Microphone", chk | t, 290, 45, 78, 20, ID_MIC);
    mk(p, "BUTTON", "Keyboard", grp, 8, 92, 364, 84, 0);
    mk(p, "STATIC", "Apply Windows key combinations:", 0, 24, 110, 340, 16, 0);
    let c = mk(p, "COMBOBOX", "", dl | t, 24, 132, 260, 120, ID_KEYB);
    combo_fill(c, &["On the local computer", "On the remote computer", "Only when using the full screen"], 2);
    mk(p, "BUTTON", "Local devices and resources", grp, 8, 186, 364, 96, 0);
    mk(p, "STATIC", "Choose the devices and resources that you want to use in your remote session.", 0, 24, 204, 340, 32, 0);
    mk(p, "BUTTON", "Printers", chk | t, 24, 240, 100, 20, ID_PRINT);
    mk(p, "BUTTON", "Clipboard", chk | t, 130, 240, 100, 20, ID_CLIP);
    mk(p, "BUTTON", "Drives", chk | t, 236, 240, 70, 20, ID_DRIVES);
    mk(p, "BUTTON", "Smart cards", chk | t, 310, 240, 62, 20, ID_SMART);
    mk(p, "BUTTON", "WebAuthn (Windows Hello or security keys)", chk | t, 24, 260, 340, 20, ID_WEBAUTHN);
    set_check(h, ID_WEBAUTHN, true);
    set_check(h, ID_PRINT, true);
    set_check(h, ID_CLIP, true);

    // ---- Experience ----
    let p = panels[3];
    mk(p, "BUTTON", "Performance", grp, 8, 4, 364, 232, 0);
    mk(p, "STATIC", "Choose your connection speed to optimize performance.", 0, 24, 22, 340, 18, 0);
    let c = mk(p, "COMBOBOX", "", dl | t, 24, 44, 330, 160, ID_PERF);
    combo_fill(c, &["Detect connection quality automatically", "Modem (56 kbps)", "Low-speed broadband (256 kbps - 2 Mbps)",
        "Satellite (2 Mbps - 16 Mbps with high latency)", "High-speed broadband (2 Mbps - 10 Mbps)",
        "WAN (10 Mbps or higher with high latency)", "LAN (10 Mbps or higher)"], 0);
    let names = ["Desktop background", "Font smoothing", "Desktop composition", "Show window contents while dragging", "Menu and window animation", "Visual styles"];
    for (i, n) in names.iter().enumerate() {
        mk(p, "BUTTON", n, chk | t, 24, 76 + 24 * i as i32, 330, 20, ID_F0 + i as isize);
    }
    apply_preset(h, 0);
    mk(p, "BUTTON", "Persistent bitmap caching", chk | t, 8, 250, 360, 20, ID_BMP);
    mk(p, "BUTTON", "Reconnect if the connection is dropped", chk | t, 8, 276, 360, 20, ID_RECON);
    set_check(h, ID_BMP, true);
    set_check(h, ID_RECON, true);

    // ---- Advanced ----
    let p = panels[4];
    mk(p, "BUTTON", "Server authentication", grp, 8, 4, 364, 88, 0);
    mk(p, "STATIC", "If server authentication fails:", 0, 24, 22, 340, 18, 0);
    let c = mk(p, "COMBOBOX", "", dl | t, 24, 46, 260, 100, ID_AUTH);
    combo_fill(c, &["Connect and don't warn me", "Do not connect", "Warn me"], 2);
    mk(p, "BUTTON", "Connect from anywhere", grp, 8, 104, 364, 100, 0);
    mk(p, "STATIC", "Configure settings to connect through Remote Desktop Gateway when I am working remotely.", 0, 24, 122, 340, 34, 0);
    mk(p, "BUTTON", "Settings...", t, 24, 164, 110, 24, ID_GWSET);

    // bottom row
    mk(h, "STATIC", "", 0, 10, 472, 230, 18, ID_STATUS);
    mk(h, "BUTTON", "Connect", 1 | t, 310, 466, 86, 26, ID_CONNECT);
    mk(h, "STATIC", &format!("rusty-mstsc v{} - GitHub", env!("CARGO_PKG_VERSION")),
        0x0100, 10, 498, 300, 18, ID_LINK); // SS_NOTIFY: makes the label clickable    
    show_page(h, 0);
    refresh_hist(h);
}

unsafe fn show_page(h: HWND, n: usize) {
    let panels = ST.with(|s| s.borrow().panels.clone());
    for (i, p) in panels.iter().enumerate() {
        let _ = ShowWindow(*p, if i == n { SW_SHOW } else { SW_HIDE });
    }
    let _ = h;
}

unsafe fn apply_preset(h: HWND, i: usize) {
    for (k, v) in PRESETS[i.min(6)].iter().enumerate() { set_check(h, ID_F0 + k as isize, *v); }
}
unsafe fn update_size_lbl(h: HWND) {
    let i = slider(h) as usize;
    let s = if i >= 8 { "Full Screen".to_string() } else { format!("{} by {} pixels", RES[i].0, RES[i].1) };
    set_text(h, ID_SIZELBL, &s);
}

unsafe fn refresh_hist(h: HWND) {
    let c = ctl(h, ID_SERVER);
    SendMessageW(c, CB_RESETCONTENT, None, None);
    ST.with(|st| for x in &st.borrow().hist {
        let w = wide(&x.server);
        SendMessageW(c, CB_ADDSTRING, None, Some(LPARAM(w.as_ptr() as isize)));
    });
}
unsafe fn apply_hist(h: HWND, e: &Hist) {
    set_text(h, ID_SERVER, &e.server);
    set_text(h, ID_USER, &e.user);
    set_text(h, ID_PASS, ""); // password typed for another host
    ST.with(|s| {
        let mut s = s.borrow_mut();
        if !e.gw.is_empty() { s.gw.mode = 1; s.gw.host = e.gw.clone(); }
        else if s.gw.mode == 1 { s.gw.mode = 2; } // don't carry previous gateway to a direct host
    });
    update_cred_btns(h);
}
unsafe fn hist_pick(h: HWND) {
    let i = csel(h, ID_SERVER);
    if i < 0 { return; }
    if let Some(e) = ST.with(|st| st.borrow().hist.get(i as usize).cloned()) { apply_hist(h, &e); }
}

// ================= last-used settings =================
const UI_CHECKS: [isize; 14] = [ID_MON, ID_BAR, ID_PRINT, ID_CLIP, ID_DRIVES, ID_SMART,
    ID_F0, ID_F0 + 1, ID_F0 + 2, ID_F0 + 3, ID_F0 + 4, ID_F0 + 5, ID_BMP, ID_RECON];
const UI_COMBOS: [isize; 5] = [ID_COLOR, ID_AUDIO, ID_KEYB, ID_PERF, ID_AUTH];

unsafe fn set_slider(h: HWND, i: i32) {
    SendMessageW(ctl(h, ID_SLIDER), 0x405, Some(WPARAM(1)), Some(LPARAM(i as isize)));
    update_size_lbl(h);
}
unsafe fn ui_apply(h: HWND, v: &str) {
    let n: Vec<i32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
    let base = 2 + UI_CHECKS.len() + UI_COMBOS.len();
    if n.len() < base { return; }
    if n.len() >= base + 2 {
        set_check(h, ID_MIC, n[base] != 0);
        set_check(h, ID_WEBAUTHN, n[base + 1] != 0);
    }
    set_slider(h, n[0].clamp(0, 8));
    set_check(h, ID_SAVECRED, n[1] != 0);
    for (i, id) in UI_CHECKS.iter().enumerate() { set_check(h, *id, n[2 + i] != 0); }
    for (i, id) in UI_COMBOS.iter().enumerate() { set_csel(h, *id, n[2 + UI_CHECKS.len() + i].max(0)); }
}
// remember current settings (unless from .rdp//f) and write config
unsafe fn persist(h: HWND) {
    if !ST.with(|s| s.borrow().no_persist) {
        let mut n = vec![slider(h), checked(h, ID_SAVECRED) as i32];
        n.extend(UI_CHECKS.iter().map(|id| checked(h, *id) as i32));
        n.extend(UI_COMBOS.iter().map(|id| csel(h, *id)));
        n.extend([ID_MIC, ID_WEBAUTHN].iter().map(|id| checked(h, *id) as i32));
        let v = n.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
        ST.with(|s| s.borrow_mut().ui = v);
    }
    cfg_save();
}

// ================= .rdp file =================
fn rdp_read(path: &str) -> Option<String> {
    let b = std::fs::read(path).ok()?;
    if b.starts_with(&[0xFF, 0xFE]) {
        let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(String::from_utf16_lossy(&u))
    } else { Some(String::from_utf8_lossy(&b).into_owned()) }
}
// UTF-16LE + BOM + CRLF, same as mstsc
fn rdp_write(path: &std::path::Path, text: &str) -> std::io::Result<()> {
    let mut b = vec![0xFF, 0xFE];
    for l in text.lines() {
        b.extend(l.encode_utf16().chain("\r\n".encode_utf16()).flat_map(|c| c.to_le_bytes()));
    }
    std::fs::write(path, b)
}
// keep lines of the opened file that this UI does not manage
fn rdp_merge(new: &str, old: &str) -> String {
    let key = |l: &str| l.split(':').next().unwrap_or("").trim().to_lowercase();
    // never carry over: secrets, port (now in full address), signature (invalid after edit)
    let mut own: std::collections::HashSet<String> =
        ["password 51", "gatewayaccesstoken", "server port", "signature", "signscope"].iter().map(|s| s.to_string()).collect();
    own.extend(new.lines().map(key));
    let mut out = new.to_string();
    for l in old.lines() {
        if l.contains(':') && !own.contains(&key(l)) { out += l; out.push('\n'); }
    }
    out
}
unsafe fn file_dialog(h: HWND, save: bool) -> Option<String> {
    let mut buf = [0u16; 520];
    let filter: Vec<u16> = "RDP files\0*.rdp\0All files\0*.*\0\0".encode_utf16().collect();
    let ext = wide("rdp");
    let mut o = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: h,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        lpstrDefExt: PCWSTR(ext.as_ptr()),
        Flags: if save { OFN_OVERWRITEPROMPT } else { OFN_FILEMUSTEXIST },
        ..Default::default()
    };
    let ok = if save { GetSaveFileNameW(&mut o) } else { GetOpenFileNameW(&mut o) };
    if !ok.as_bool() { return None; }
    let n = buf.iter().position(|c| *c == 0).unwrap_or(0);
    Some(String::from_utf16_lossy(&buf[..n]))
}
unsafe fn rdp_load(h: HWND) {
    if let Some(p) = file_dialog(h, false) { rdp_load_path(h, p); }
}
unsafe fn rdp_load_path(h: HWND, p: String) -> bool {
    let Some(t) = rdp_read(&p) else { set_status(h, "Cannot read file"); return false };
    set_text(h, ID_USER, "");
    set_text(h, ID_PASS, "");
    let (mut port, mut ct, mut auto, mut admin) = (0, 0, -1, false);
    let (mut dw, mut dh, mut full) = (0, 0, false);
    let (mut gh, mut gum, mut gcs, mut share, mut tok) = (String::new(), -1i32, -1i32, false, String::new());
    for l in t.lines() {
        let mut it = l.trim().splitn(3, ':');
        let (Some(k), Some(_ty), Some(v)) = (it.next(), it.next(), it.next()) else { continue };
        let n = v.trim().parse::<i32>().unwrap_or(0);
        match k.trim().to_lowercase().as_str() {
            "full address" => set_text(h, ID_SERVER, v),
            "username" => set_text(h, ID_USER, v),
            "gatewayhostname" => gh = v.trim().to_string(),
            "gatewayusagemethod" => gum = n,
            "gatewaycredentialssource" => gcs = n,
            "promptcredentialonce" => share = n == 1,
            "gatewayaccesstoken" => tok = v.trim().to_string(),
            "server port" => port = n,
            "audiocapturemode" => set_check(h, ID_MIC, n == 1),
            "redirectwebauthn" => set_check(h, ID_WEBAUTHN, n == 1),
            "connection type" => ct = n,
            "networkautodetect" => auto = n,
            "administrative session" => admin = n == 1,
            "disable wallpaper" => set_check(h, ID_F0, n == 0),
            "allow font smoothing" => set_check(h, ID_F0 + 1, n == 1),
            "allow desktop composition" => set_check(h, ID_F0 + 2, n == 1),
            "disable full window drag" => set_check(h, ID_F0 + 3, n == 0),
            "disable menu anims" => set_check(h, ID_F0 + 4, n == 0),
            "disable themes" => set_check(h, ID_F0 + 5, n == 0),
            "redirectclipboard" => set_check(h, ID_CLIP, n == 1),
            "redirectprinters" => set_check(h, ID_PRINT, n == 1),
            "redirectsmartcards" => set_check(h, ID_SMART, n == 1),
            "drivestoredirect" => set_check(h, ID_DRIVES, !v.is_empty()),
            "screen mode id" => full = n == 2,
            "desktopwidth" => dw = n,
            "desktopheight" => dh = n,
            "session bpp" => if let Some(i) = BPP.iter().position(|b| *b == n) { set_csel(h, ID_COLOR, i as i32) },
            "use multimon" => set_check(h, ID_MON, n == 1),
            "audiomode" => set_csel(h, ID_AUDIO, n.clamp(0, 2)),
            "keyboardhook" => set_csel(h, ID_KEYB, n.clamp(0, 2)),
            "authentication level" => set_csel(h, ID_AUTH, n.clamp(0, 2)),
            "bitmapcachepersistenable" => set_check(h, ID_BMP, n == 1),
            "autoreconnection enabled" => set_check(h, ID_RECON, n == 1),
            "displayconnectionbar" => set_check(h, ID_BAR, n == 1),
            _ => {}
        }
    }
    let idx = if full { 8 } else { RES.iter().position(|r| r.0 == dw && r.1 == dh).unwrap_or(2) as isize };
    set_slider(h, idx as i32);
    if auto == 1 { set_csel(h, ID_PERF, 0); }
    else if let Some(i) = NETTYPE.iter().position(|c| *c == ct) { set_csel(h, ID_PERF, i as i32); }
    let server = text(h, ID_SERVER).trim().to_string();
    if port > 0 && port != 3389 && !server.is_empty() && split_port(&server).1.is_none() {
        let v = if server.contains(':') { format!("[{server}]:{port}") } else { format!("{server}:{port}") };
        set_text(h, ID_SERVER, &v);
    }
    let mode = if gum == 4 || gum == 0 { 2 } else if !gh.is_empty() { 1 } else if gum >= 1 { 0 } else { 2 };
    let logon = if !tok.is_empty() || gcs == 5 { 3 } else { match gcs { 0 => 1, 1 => 2, _ => 0 } };
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.gw = GwCfg { mode, host: gh.clone(), logon, bypass: gum == 2, token: tok.clone(), share };
        s.cur_file = Some(p);
        s.admin = admin;
        s.no_persist = true;
    });
    update_cred_btns(h);
    set_status(h, "Loaded");
    true
}
// "host:port", "[v6]:port", bare v6 or host
fn split_port(server: &str) -> (String, Option<u16>) {
    let s = server.trim();
    if let Some(r) = s.strip_prefix('[') {
        if let Some((h, rest)) = r.split_once(']') {
            return (h.to_string(), rest.strip_prefix(':').and_then(|p| p.parse().ok()));
        }
    }
    if s.matches(':').count() == 1 {
        if let Some((h, p)) = s.split_once(':') {
            if let Ok(p) = p.parse() { return (h.to_string(), Some(p)); }
        }
    }
    (s.to_string(), None)
}
// Credential Manager entry like mstsc "Remember me": TERMSRV/<host>
fn cred_target(server: &str) -> String { format!("TERMSRV/{}", split_port(server).0) }
unsafe fn save_cred(server: &str, user: &str, pw: &str) -> bool {
    let target = wide(&cred_target(server));
    let mut u = wide(user);
    let blob: Vec<u8> = pw.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC, // same as cmdkey /generic:TERMSRV/host; domain type can't be read back
        TargetName: PWSTR(target.as_ptr() as *mut u16),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_ptr() as *mut u8,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: PWSTR(u.as_mut_ptr()),
        ..Default::default()
    };
    let ok = CredWriteW(&cred, 0).is_ok();
    // drop the old-format entry so only one remains
    if ok { let _ = CredDeleteW(PCWSTR(target.as_ptr()), CRED_TYPE_DOMAIN_PASSWORD, Some(0)); }
    ok
}
const CRED_TYPES: [CRED_TYPE; 2] = [CRED_TYPE_GENERIC, CRED_TYPE_DOMAIN_PASSWORD];
// (user, password) of the saved entry. Password is None for domain-type entries (not readable).
unsafe fn read_cred(server: &str) -> Option<(String, Option<String>)> {
    if server.trim().is_empty() { return None; }
    let t = wide(&cred_target(server));
    for ty in CRED_TYPES {
        let mut p: *mut CREDENTIALW = std::ptr::null_mut();
        if CredReadW(PCWSTR(t.as_ptr()), ty, Some(0), &mut p).is_ok() {
            let c = &*p;
            let u = if c.UserName.is_null() { String::new() } else { c.UserName.to_string().unwrap_or_default() };
            let pw = if ty == CRED_TYPE_GENERIC && !c.CredentialBlob.is_null() && c.CredentialBlobSize >= 2 {
                let b = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize);
                let w: Vec<u16> = b.chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]])).collect();
                Some(String::from_utf16_lossy(&w))
            } else { None };
            CredFree(p as *const c_void);
            return Some((u, pw));
        }
    }
    None
}
fn user_matches(typed: &str, saved: &str) -> bool { typed.is_empty() || typed.eq_ignore_ascii_case(saved) }
unsafe fn saved_cred_exists(server: &str) -> bool { read_cred(server).is_some() }
// Edit/Delete state, masked placeholder and hint, so a blank password box doesn't look unsaved
unsafe fn update_cred_btns(h: HWND) {
    let cred = read_cred(&text(h, ID_SERVER));
    let _ = EnableWindow(ctl(h, ID_CREDEDIT), cred.is_some());
    let _ = EnableWindow(ctl(h, ID_CREDDEL), cred.is_some());
    let typed = text(h, ID_USER);
    let (cue, hint) = match &cred {
        Some((u, Some(_))) if user_matches(&typed, u) => ("\u{25CF}".repeat(8), "Password is saved. Leave blank to use it.".to_string()),
        Some((u, Some(_))) => (String::new(), format!("Saved password belongs to {u}.")),
        Some((_, None)) => ("\u{25CF}".repeat(8), "Saved in old format. Use Edit... to re-save.".to_string()),
        None => (String::new(), String::new()),
    };
    let w = wide(&cue);
    SendMessageW(ctl(h, ID_PASS), EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(w.as_ptr() as isize)));
    set_text(h, ID_CREDLBL, &hint);
}
unsafe fn delete_cred(h: HWND) {
    let server = text(h, ID_SERVER);
    let msg = HSTRING::from(format!("Delete saved credentials for {}?", server.trim()));
    if MessageBoxW(Some(h), &msg, w!("rusty-mstsc"), MB_YESNO | MB_ICONQUESTION) != IDYES { return; }
    let t = wide(&cred_target(&server));
    let mut any = false;
    for ty in CRED_TYPES { any |= CredDeleteW(PCWSTR(t.as_ptr()), ty, Some(0)).is_ok(); }
    set_status(h, if any { "Saved credentials deleted" } else { "Delete failed" });
    update_cred_btns(h);
}
unsafe fn edit_cred(h: HWND) {
    let server = text(h, ID_SERVER);
    let Some(old) = read_cred(&server).map(|c| c.0) else { return };
    let mut user = [0u16; 514];
    let mut pass = [0u16; 257];
    for (d, c) in user.iter_mut().zip(old.encode_utf16().take(513)) { *d = c; }
    let msg = wide(&format!("Enter new credentials for {}", server.trim()));
    let info = CREDUI_INFOW {
        cbSize: std::mem::size_of::<CREDUI_INFOW>() as u32,
        hwndParent: h,
        pszMessageText: PCWSTR(msg.as_ptr()),
        pszCaptionText: w!("Edit saved credentials"),
        ..Default::default()
    };
    let target = wide(&cred_target(&server));
    let mut save = BOOL(0);
    let r = CredUIPromptForCredentialsW(Some(&info), PCWSTR(target.as_ptr()), None, 0, &mut user, &mut pass,
        Some(&mut save), CREDUI_FLAGS_GENERIC_CREDENTIALS | CREDUI_FLAGS_ALWAYS_SHOW_UI | CREDUI_FLAGS_DO_NOT_PERSIST);
    if r.0 != 0 { return; } // cancelled
    let s = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]);
    let (u, mut p) = (s(&user), s(&pass));
    pass.fill(0);
    if u.is_empty() || p.is_empty() { set_status(h, "User name and password required"); return; }
    let ok = save_cred(&server, &u, &p);
    p.clear();
    if ok { set_text(h, ID_USER, &u); }
    set_status(h, if ok { "Saved credentials updated" } else { "Could not save credentials" });
    update_cred_btns(h);
}

// DPAPI-encrypt password for "password 51:b:" (current-user scope), hex-encoded
unsafe fn dpapi_hex(pw: &str) -> Option<String> {
    let bytes: Vec<u8> = pw.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
    let inb = CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB::default();
    CryptProtectData(&inb, w!(""), None, None, None, 0, &mut out).ok()?;
    let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize);
    let hex: String = v.iter().map(|b| format!("{:02X}", b)).collect();
    let _ = LocalFree(Some(HLOCAL(out.pbData as *mut c_void)));
    Some(hex)
}

unsafe fn dpapi_unhex(hex: &str) -> Option<String> {
    let b: Vec<u8> = (0..hex.len() / 2).filter_map(|i| u8::from_str_radix(hex.get(2 * i..2 * i + 2)?, 16).ok()).collect();
    if b.is_empty() { return None; }
    let inb = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB::default();
    CryptUnprotectData(&inb, None, None, None, None, 0, &mut out).ok()?;
    let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize);
    let u: Vec<u16> = v.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let _ = LocalFree(Some(HLOCAL(out.pbData as *mut c_void)));
    Some(String::from_utf16_lossy(&u))
}

// launch=true: temp file for mstsc.exe (adds DPAPI password)
unsafe fn build_rdp(h: HWND, launch: bool) -> String {
    let gw = ST.with(|s| s.borrow().gw.clone());
    let i = slider(h) as usize;
    let (w, hh) = if i >= 8 { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) } else { RES[i] };
    let mut o = String::new();
    o += &format!("full address:s:{}\nusername:s:{}\n", text(h, ID_SERVER), text(h, ID_USER));
    let mut has_pw = false;
    let saved = launch && saved_cred_exists(&text(h, ID_SERVER));
    if launch {
        let pw = text(h, ID_PASS);
        if !pw.is_empty() {
            if let Some(hex) = dpapi_hex(&pw) { o += &format!("password 51:b:{}\n", hex); has_pw = true; }
        }
    }
    o += &format!("screen mode id:i:{}\ndesktopwidth:i:{}\ndesktopheight:i:{}\n", if i >= 8 { 2 } else { 1 }, w, hh);
    o += &format!("session bpp:i:{}\nuse multimon:i:{}\n", BPP[csel(h, ID_COLOR).clamp(0, 3) as usize], checked(h, ID_MON) as i32);
    o += &format!("displayconnectionbar:i:{}\n", checked(h, ID_BAR) as i32);
    o += &format!("audiomode:i:{}\nkeyboardhook:i:{}\n", csel(h, ID_AUDIO).max(0), csel(h, ID_KEYB).max(0));
    o += &format!("redirectprinters:i:{}\nredirectclipboard:i:{}\nredirectsmartcards:i:{}\n",
        checked(h, ID_PRINT) as i32, checked(h, ID_CLIP) as i32, checked(h, ID_SMART) as i32);
    o += &format!("drivestoredirect:s:{}\n", if checked(h, ID_DRIVES) { "*" } else { "" });
    o += &format!("bitmapcachepersistenable:i:{}\nautoreconnection enabled:i:{}\n", checked(h, ID_BMP) as i32, checked(h, ID_RECON) as i32);
    let perf = csel(h, ID_PERF).clamp(0, 6) as usize;
    let f = |k: isize| checked(h, ID_F0 + k) as i32;
    o += &format!("connection type:i:{}\nnetworkautodetect:i:{}\nbandwidthautodetect:i:1\n", NETTYPE[perf], (perf == 0) as i32);
    o += &format!("disable wallpaper:i:{}\nallow font smoothing:i:{}\nallow desktop composition:i:{}\n", 1 - f(0), f(1), f(2));
    o += &format!("disable full window drag:i:{}\ndisable menu anims:i:{}\ndisable themes:i:{}\n", 1 - f(3), 1 - f(4), 1 - f(5));
    o += &format!("audiocapturemode:i:{}\nredirectwebauthn:i:{}\n", checked(h, ID_MIC) as i32, checked(h, ID_WEBAUTHN) as i32);
    o += &format!("dynamic resolution:i:1\nadministrative session:i:{}\n", ST.with(|s| s.borrow().admin) as i32);
    o += &format!("authentication level:i:{}\nenablecredsspsupport:i:1\nprompt for credentials:i:{}\n", csel(h, ID_AUTH).max(0), if has_pw || saved { 0 } else { 1 });
    let tokmode = gw.mode == 1 && gw.logon == 3;
    let usage = match gw.mode { 1 => if gw.bypass && !tokmode { 2 } else { 1 }, 0 => 3, _ => 4 };
    o += &format!("gatewayhostname:s:{}\ngatewayusagemethod:i:{}\ngatewayprofileusagemethod:i:{}\ngatewaycredentialssource:i:{}\npromptcredentialonce:i:{}\n",
        if gw.mode == 1 { gw.host.trim() } else { "" }, usage, if gw.mode == 1 { 1 } else { 0 },
        CREDSRC[gw.logon.clamp(0, 3) as usize], gw.share as i32);
    if launch && gw.mode == 1 && gw.logon == 3 && !gw.token.trim().is_empty() {
        o += &format!("gatewayaccesstoken:s:{}\n", gw.token.trim());
    }
    o
}
unsafe fn rdp_save(h: HWND, as_new: bool) {
    let g = ST.with(|s| s.borrow().gw.clone());
    if g.mode == 1 && g.logon == 3 {
        let r = MessageBoxW(Some(h),
            w!("The Gateway Access Token will not be saved to the .rdp file.\n\nYou must enter it again each time you connect."),
            w!("rusty-mstsc"), MB_OKCANCEL | MB_ICONINFORMATION);
        if r == IDCANCEL { return; }
    }
    let cur = ST.with(|s| s.borrow().cur_file.clone());
    let path = match (as_new, cur) {
        (false, Some(p)) => p,
        _ => match file_dialog(h, true) { Some(p) => p, None => return },
    };
    let mut out = build_rdp(h, false);
    if let Some(old) = ST.with(|s| s.borrow().cur_file.clone()).and_then(|p| rdp_read(&p)) { out = rdp_merge(&out, &old); }
    let ok = rdp_write(std::path::Path::new(&path), &out).is_ok();
    if ok { ST.with(|s| s.borrow_mut().cur_file = Some(path)); }
    set_status(h, if ok { "Saved" } else { "Save failed" });
}

// token mode: mstscax has no token support -> real mstsc.exe with temp .rdp
unsafe fn launch_mstsc(h: HWND) {
    let n = ST.with(|s| { let mut s = s.borrow_mut(); s.next_id += 1; s.next_id });
    let p = std::env::temp_dir().join(format!("rusty-mstsc-{}-{n}.rdp", std::process::id()));
    if rdp_write(&p, &build_rdp(h, true)).is_err() { set_status(h, "Cannot write temp .rdp"); return; }
    ST.with(|s| s.borrow_mut().temps.push((p.clone(), std::time::Instant::now())));
    // optional: sign temp .rdp so mstsc skips "Unknown publisher" dialog (config.txt: sign=<SHA256 thumbprint>)
    let sign = ST.with(|s| s.borrow().sign.clone());
    if !sign.is_empty() {
        let r = std::process::Command::new(sys_exe("rdpsign.exe")).arg("/sha256").arg(&sign).arg(&p)
            .creation_flags(0x0800_0000).status();
        if !matches!(r, Ok(st) if st.success()) { set_status(h, "rdpsign failed; launching unsigned"); }
    }
    let mut cmd = std::process::Command::new(sys_exe("mstsc.exe"));
    cmd.arg(&p);
    if ST.with(|s| s.borrow().admin) { cmd.arg("/admin"); }
    match cmd.spawn() {
        Ok(_) => set_status(h, "Launched mstsc.exe (token mode)"),
        Err(e) => set_status(h, &format!("mstsc.exe failed: {e}")),
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(20));
        let _ = std::fs::remove_file(p);
    });
}
// on exit: remove temp files that the 20 s timer has not reached (mstsc gets 5 s to read)
fn cleanup_temps() {
    for (p, t) in ST.with(|s| std::mem::take(&mut s.borrow_mut().temps)) {
        if !p.exists() { continue; }
        std::thread::sleep(std::time::Duration::from_secs(5).saturating_sub(t.elapsed()));
        let _ = std::fs::remove_file(p);
    }
}
// after a crash / kill: remove old temp .rdp files
fn sweep_temps() {
    let Ok(dir) = std::fs::read_dir(std::env::temp_dir()) else { return };
    for e in dir.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        let old = e.metadata().and_then(|m| m.modified()).ok()
            .and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() > 60);
        if old && n.starts_with("rusty-mstsc-") && n.ends_with(".rdp") { let _ = std::fs::remove_file(e.path()); }
    }
}


// ================= RD Gateway Server Settings dialog =================
unsafe fn hdr_color(w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    let id = GetDlgCtrlID(HWND(l.0 as *mut c_void)) as isize;
    if id == ID_H1 || id == ID_H2 {
        let dc = HDC(w.0 as *mut c_void);
        SetTextColor(dc, COLORREF(0x00993300)); // BGR: dark blue
        let _ = SetBkMode(dc, TRANSPARENT);
        return Some(LRESULT(GetSysColorBrush(COLOR_BTNFACE).0 as isize));
    }
    None
}
thread_local! { static GWD_DONE: std::cell::Cell<bool> = std::cell::Cell::new(false); }

unsafe fn dget(d: HWND, id: isize) -> HWND { GetDlgItem(Some(d), id as i32).unwrap_or_default() }
unsafe fn dtext(d: HWND, id: isize) -> String {
    let mut b = [0u16; 4096];
    let n = GetWindowTextW(dget(d, id), &mut b);
    String::from_utf16_lossy(&b[..n as usize])
}
unsafe fn dchk(d: HWND, id: isize) -> bool { SendMessageW(dget(d, id), BM_GETCHECK, None, None).0 == 1 }
unsafe fn dset_chk(d: HWND, id: isize, on: bool) { SendMessageW(dget(d, id), BM_SETCHECK, Some(WPARAM(on as usize)), None); }
unsafe fn dlogon(d: HWND) -> i32 { SendMessageW(dget(d, D_LOGON), CB_GETCURSEL, None, None).0 as i32 }

unsafe fn gwd_update(d: HWND) {
    let use_ = dchk(d, D_USE);
    let logon = dlogon(d);
    let _ = EnableWindow(dget(d, D_HOST), use_);
    let _ = EnableWindow(dget(d, D_LOGON), use_);
    let _ = EnableWindow(dget(d, D_BYPASS), use_ && logon != 3);
    let _ = EnableWindow(dget(d, D_TOKEN), use_ && logon == 3);
}
unsafe fn gwd_save(d: HWND) {
    let mode = if dchk(d, D_USE) { 1 } else if dchk(d, D_AUTO) { 0 } else { 2 };
    let cfg = GwCfg {
        mode, host: dtext(d, D_HOST).trim().to_string(), logon: dlogon(d).clamp(0, 3),
        bypass: dchk(d, D_BYPASS), token: dtext(d, D_TOKEN).trim().to_string(), share: dchk(d, D_SHARE),
    };
    ST.with(|s| { let mut s = s.borrow_mut(); s.gw = cfg; });
    cfg_save();
}
unsafe fn gwd_close(d: HWND) {
    GWD_DONE.with(|c| c.set(true));
    let _ = DestroyWindow(d);
}
unsafe extern "system" fn gwd_proc(d: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_COMMAND => {
            match (w.0 & 0xffff) as isize {
                D_AUTO | D_USE | D_NONE | D_LOGON => gwd_update(d),
                1 => { gwd_save(d); gwd_close(d); }
                2 => gwd_close(d),
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => { gwd_close(d); LRESULT(0) }
        WM_CTLCOLORSTATIC => match hdr_color(w, l) { Some(r) => r, None => DefWindowProcW(d, m, w, l) },
        _ => DefWindowProcW(d, m, w, l),
    }
}

unsafe fn gw_dialog(main: HWND) {
    let hi = GetModuleHandleW(None).unwrap();
    let wc = WNDCLASSW {
        lpfnWndProc: Some(gwd_proc), hInstance: hi.into(), lpszClassName: w!("RmGwDlg"),
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap(),
        hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as isize as *mut _), ..Default::default()
    };
    RegisterClassW(&wc); // 2nd call fails harmlessly
    let style = WS_POPUP | WS_CAPTION | WS_SYSMENU;
    let mut rc = RECT { left: 0, top: 0, right: sc(407), bottom: sc(494) };
    let _ = AdjustWindowRect(&mut rc, style, false);
    let mut mr = RECT::default();
    let _ = GetWindowRect(main, &mut mr);
    let d = CreateWindowExW(WS_EX_DLGMODALFRAME, w!("RmGwDlg"), w!("RD Gateway Server Settings"), style,
        mr.left + sc(20), mr.top + sc(20), rc.right - rc.left, rc.bottom - rc.top, Some(main), None, Some(hi.into()), None).unwrap();

    let (f1, f2, _) = ST.with(|s| s.borrow().fonts);
    let a = mk(d, "STATIC", "Remote Desktop", 0, 20, 10, 370, 24, ID_H1);
    let b = mk(d, "STATIC", "rusty-mstsc", 0, 20, 34, 370, 40, ID_H2);
    SendMessageW(a, WM_SETFONT, Some(WPARAM(f1.0 as usize)), Some(LPARAM(1)));
    SendMessageW(b, WM_SETFONT, Some(WPARAM(f2.0 as usize)), Some(LPARAM(1)));

    let (t, rb, chk, grp, auto, pw) = (WS_TABSTOP.0, 9u32, 3u32, 7u32, 0x80u32, 0x20u32);
    mk(d, "BUTTON", "Connection settings", grp, 10, 84, 387, 244, 0);
    mk(d, "BUTTON", "Automatically detect RD Gateway server settings", rb | WS_GROUP.0 | t, 24, 106, 360, 20, D_AUTO);
    mk(d, "BUTTON", "Use these RD Gateway server settings:", rb | t, 24, 132, 360, 20, D_USE);
    mk(d, "STATIC", "Server name:", 0, 46, 162, 96, 18, 0);
    mk(d, "EDIT", "", auto | t, 150, 158, 230, 22, D_HOST);
    mk(d, "STATIC", "Logon method:", 0, 46, 192, 96, 18, 0);
    let c = mk(d, "COMBOBOX", "", 3 | WS_VSCROLL.0 | t, 150, 188, 230, 120, D_LOGON);
    combo_fill(c, &["Allow me to select later", "Ask for password", "Smart card or Windows Hello for Business", "Gateway Access Token"], 0);
    mk(d, "STATIC", "Access token:", 0, 46, 222, 96, 18, 0);
    mk(d, "EDIT", "", auto | pw | t, 150, 218, 230, 22, D_TOKEN);
    mk(d, "BUTTON", "Bypass RD Gateway server for local addresses", chk | t, 62, 250, 320, 20, D_BYPASS);
    mk(d, "BUTTON", "Do not use an RD Gateway server", rb | t, 24, 284, 360, 20, D_NONE);
    mk(d, "BUTTON", "Logon settings", grp, 10, 336, 387, 112, 0);
    mk(d, "STATIC", "User name:", 0, 24, 358, 80, 18, 0);
    mk(d, "STATIC", "None specified", 0, 130, 358, 240, 18, D_USERLBL);
    mk(d, "STATIC", "You will be asked for credentials when you connect to this RD Gateway server.", 0, 24, 382, 360, 32, 0);
    mk(d, "BUTTON", "Use my RD Gateway credentials for the remote computer", chk | t, 24, 420, 360, 20, D_SHARE);
    mk(d, "BUTTON", "OK", 1 | t, 240, 458, 75, 26, 1);
    mk(d, "BUTTON", "Cancel", t, 322, 458, 75, 26, 2);

    // load current settings (bypass unchecked by default)
    let g = ST.with(|s| s.borrow().gw.clone());
    let _ = SetWindowTextW(dget(d, D_HOST), &HSTRING::from(g.host.as_str()));
    let _ = SetWindowTextW(dget(d, D_TOKEN), &HSTRING::from(g.token.as_str()));
    dset_chk(d, D_AUTO, g.mode == 0);
    dset_chk(d, D_USE, g.mode == 1);
    dset_chk(d, D_NONE, g.mode == 2);
    dset_chk(d, D_BYPASS, g.bypass);
    dset_chk(d, D_SHARE, g.share);
    SendMessageW(dget(d, D_LOGON), CB_SETCURSEL, Some(WPARAM(g.logon.clamp(0, 3) as usize)), None);
    gwd_update(d);

    // modal loop
    let _ = EnableWindow(main, false);
    let _ = ShowWindow(d, SW_SHOW);
    GWD_DONE.with(|c| c.set(false));
    let mut msg = MSG::default();
    while !GWD_DONE.with(|c| c.get()) && GetMessageW(&mut msg, None, 0, 0).into() {
        if select_all_key(&msg) { continue; }
        if !IsDialogMessageW(d, &msg).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let _ = EnableWindow(main, true);
    let _ = SetForegroundWindow(main);
}


// ================= auto-update (GitHub releases via curl.exe) =================
// config.txt: update=<owner>/<repo>   (or full URL returning GitHub-release-style JSON)
// release needs an asset ending .exe; optional asset ending .sha256 (SHA-256 hex) is verified
use std::os::windows::process::CommandExt;
use std::sync::Mutex;
static UPD: Mutex<Option<(String, String, String)>> = Mutex::new(None); // version, exe url, sha url

fn curl_run(args: &[&str]) -> Option<std::process::Output> {
    let o = std::process::Command::new(sys_exe("curl.exe")).args(["-sSfL", "--max-time", "120", "-H", "User-Agent: rusty-mstsc"])
        .args(args).creation_flags(0x0800_0000).output().ok()?;
    if o.status.success() { Some(o) } else { None }
}
fn curl_text(url: &str) -> Option<String> {
    let o = curl_run(&["-H", "Accept: application/vnd.github+json", url])?;
    Some(String::from_utf8_lossy(&o.stdout).into_owned())
}
fn json_strs(body: &str, key: &str) -> Vec<String> {
    let pat = format!("\"{}\"", key);
    let mut out = vec![];
    let mut from = 0;
    while let Some(i) = body[from..].find(&pat) {
        let mut j = from + i + pat.len();
        let b = body.as_bytes();
        while j < b.len() && (b[j] == b' ' || b[j] == b':' || b[j] == b'\n' || b[j] == b'\r' || b[j] == b'\t') { j += 1; }
        if j < b.len() && b[j] == b'"' {
            let st = j + 1;
            if let Some(e) = body[st..].find('"') { out.push(body[st..st + e].to_string()); j = st + e; }
        }
        from = j.max(from + 1);
    }
    out
}
fn ver_parts(v: &str) -> Vec<u32> {
    v.trim().trim_start_matches('v').split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect()
}
fn is_newer(a: &str, b: &str) -> bool { ver_parts(a) > ver_parts(b) }

fn check_update(hwnd: isize, src: String) {
    let url = if src.starts_with("http") { src } else { format!("https://api.github.com/repos/{}/releases/latest", src) };
    let Some(body) = curl_text(&url) else { return };
    let Some(tag) = json_strs(&body, "tag_name").into_iter().next() else { return };
    let ver = tag.trim_start_matches('v').to_string();
    if !is_newer(&ver, env!("CARGO_PKG_VERSION")) { return; }
    let urls = json_strs(&body, "browser_download_url");
    let Some(exe) = urls.iter().find(|u| u.to_lowercase().ends_with(".exe")).cloned() else { return };
    // checksum mandatory
    let Some(sha) = urls.iter().find(|u| u.to_lowercase().ends_with(".sha256")).cloned() else { return };
    if !exe.starts_with("https://") || !sha.starts_with("https://") { return; }
    *UPD.lock().unwrap() = Some((ver, exe, sha));
    unsafe { let _ = PostMessageW(Some(HWND(hwnd as *mut c_void)), WM_UPDATE_AVAIL, WPARAM(0), LPARAM(0)); }
}

fn download_update(hwnd: isize, exe: String, sha: String) {
    let ok = (|| -> Option<()> {
        let tmp = std::env::temp_dir().join("rusty-mstsc-update.exe");
        let _ = std::fs::remove_file(&tmp);
        curl_run(&["-o", tmp.to_str()?, &exe])?;
        let want: String = curl_text(&sha)?.split_whitespace().next()?.to_lowercase();
        let o = std::process::Command::new(sys_exe("certutil.exe")).args(["-hashfile", tmp.to_str()?, "SHA256"])
            .creation_flags(0x0800_0000).output().ok()?;
        let out = String::from_utf8_lossy(&o.stdout).into_owned();
        let got: String = out.lines().nth(1)?.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
        if got != want { let _ = std::fs::remove_file(&tmp); return None; }
        Some(())
    })().is_some();
    unsafe {
        let _ = PostMessageW(Some(HWND(hwnd as *mut c_void)), if ok { WM_UPDATE_READY } else { WM_UPDATE_FAIL }, WPARAM(0), LPARAM(0));
    }
}

// swap running exe (rename is allowed while running), start new one, quit
unsafe fn apply_update(h: HWND) {
    if !confirm_exit(h) { set_status(h, "Update postponed"); return; }
    persist(h);
    let tmp = std::env::temp_dir().join("rusty-mstsc-update.exe");
    let Ok(cur) = std::env::current_exe() else { set_status(h, "Update failed"); return };
    let old = std::path::PathBuf::from(format!("{}.old", cur.display()));
    let _ = std::fs::remove_file(&old);
    if std::fs::rename(&cur, &old).is_err() { set_status(h, "Update failed: cannot replace exe (permissions?)"); return; }
    if std::fs::copy(&tmp, &cur).is_err() {
        let _ = std::fs::rename(&old, &cur);
        set_status(h, "Update failed: copy error");
        return;
    }
    let _ = std::fs::remove_file(&tmp);
    let _ = std::process::Command::new(&cur).spawn();
    let _ = DestroyWindow(h);
}

unsafe fn on_update_avail(h: HWND) {
    let Some((ver, exe, sha)) = UPD.lock().unwrap().take() else { return };
    // already installed this version once, but this copy still reports an older one: don't loop
    if ST.with(|s| s.borrow().tried == ver) {
        set_status(h, &format!("v{ver} was installed but this copy still reports v{}. Check the release .exe.", env!("CARGO_PKG_VERSION")));
        return;
    }
    let msg = format!("rusty-mstsc {} is available (current {}).\n\nDownload and install now? The app will restart.", ver, env!("CARGO_PKG_VERSION"));
    let r = MessageBoxW(Some(h), &HSTRING::from(msg), w!("rusty-mstsc update"), MB_YESNO | MB_ICONINFORMATION);
    if r == IDYES {
        ST.with(|s| s.borrow_mut().tried = ver.clone());
        cfg_save();
        set_status(h, "Downloading update...");
        let hw = h.0 as isize;
        std::thread::spawn(move || download_update(hw, exe, sha));
    }
}

// ================= session window (hosts the RDP control) =================
unsafe extern "system" fn sess_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_SIZE => {
            if let Ok(c) = GetWindow(h, GW_CHILD) {
                let (cw, ch) = ((l.0 & 0xffff) as i32, ((l.0 >> 16) & 0xffff) as i32);
                let _ = MoveWindow(c, 0, 0, cw, ch, true);
            }
            // debounce: fires once dragging pauses
            if w.0 != SIZE_MINIMIZED as usize { SetTimer(Some(h), TIMER_RESIZE, 600, None); }
            LRESULT(0)
        }
        WM_TIMER if w.0 == TIMER_RESIZE => {
            let _ = KillTimer(Some(h), TIMER_RESIZE);
            resize_session(h);
            LRESULT(0)
        }
        WM_SETFOCUS => {
            if let Ok(c) = GetWindow(h, GW_CHILD) { let _ = SetFocus(Some(c)); }
            LRESULT(0)
        }
        WM_CLOSE => {
            let main = ST.with(|s| s.borrow().main);
            let _ = PostMessageW(Some(main), WM_SESS_CLOSE, WPARAM(h.0 as usize), LPARAM(0));
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

// ask the server to change resolution (IMsRdpClient9, server 8.1+). SmartSizing covers failures.
unsafe fn resize_session(win: HWND) {
    let Some((id, rdp, last, retries)) = ST.with(|s| s.borrow().sessions.iter()
        .find(|x| x.win == win && x.dynres).map(|x| (x.id, x.rdp.clone(), x.last, x.retries))) else { return };
    if IsIconic(win).as_bool() || rdp.get_i32("Connected") != 1 { return; }
    let mut rc = RECT::default();
    if rdp.get_i32("FullScreen") != 0 {
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(MonitorFromWindow(win, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() { return; }
        rc = mi.rcMonitor;
    } else if GetClientRect(win, &mut rc).is_err() { return; }
    let w = (rc.right - rc.left).clamp(200, 8192) & !1;
    let h = (rc.bottom - rc.top).clamp(200, 8192);
    if (w, h) == last { return; }
    let scale = (dpi() * 100 / 96).clamp(100, 500);
    // width, height, physical w/h (0 = unknown), orientation, desktop scale, device scale
    let mut args = [w.to_v(), h.to_v(), 0.to_v(), 0.to_v(), 0.to_v(), scale.to_v(), 100.to_v()];
    let ok = rdp.invoke("UpdateSessionDisplaySettings", DISPATCH_METHOD, &mut args).is_ok();
    ST.with(|s| if let Some(x) = s.borrow_mut().sessions.iter_mut().find(|x| x.id == id) {
        if ok { x.last = (w, h); x.retries = 0; } else { x.retries = x.retries.saturating_add(1); }
    });
    // display channel may not be ready right after logon
    if !ok && retries < 5 { SetTimer(Some(win), TIMER_RESIZE, 1500, None); }
}

type AxInit = unsafe extern "system" fn() -> BOOL;
type AxGet = unsafe extern "system" fn(HWND, *mut *mut c_void) -> HRESULT;

unsafe fn make_host(parent: HWND) -> Option<(HWND, Disp)> {
    let atl = LoadLibraryExW(w!("atl.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
    let init: AxInit = std::mem::transmute(GetProcAddress(atl, s!("AtlAxWinInit"))?);
    let get: AxGet = std::mem::transmute(GetProcAddress(atl, s!("AtlAxGetControl"))?);
    let _ = init();
    let mut rc = RECT::default();
    let _ = GetClientRect(parent, &mut rc);
    for clsid in CLSIDS {
        let Ok(hw) = CreateWindowExW(
            WINDOW_EX_STYLE(0), w!("AtlAxWin"), &HSTRING::from(clsid),
            WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS | WS_CLIPCHILDREN,
            0, 0, rc.right, rc.bottom, Some(parent), None, None, None,
        ) else { continue };
        let mut p: *mut c_void = std::ptr::null_mut();
        if get(hw, &mut p).is_ok() && !p.is_null() {
            let unk = IUnknown::from_raw(p);
            if let Ok(d) = unk.cast::<IDispatch>() { return Some((hw, Disp(d))); }
        }
        let _ = DestroyWindow(hw);
    }
    None
}

unsafe fn remember(h: HWND, server: &str, user: &str, gw: &str) {
    ST.with(|st| {
        let mut st = st.borrow_mut();
        st.hist.retain(|x| !x.server.eq_ignore_ascii_case(server));
        st.hist.insert(0, Hist { server: server.into(), user: user.into(), gw: gw.into() });
        st.hist.truncate(15);
    });
    cfg_save();
    refresh_hist(h);
    set_text(h, ID_SERVER, server);
}

unsafe fn connect(h: HWND) {
    let server = text(h, ID_SERVER).trim().to_string();
    if server.is_empty() { set_status(h, "Enter computer name"); return; }
    let (host, port) = split_port(&server);
    let gw = ST.with(|s| s.borrow().gw.clone());
    let admin = ST.with(|s| s.borrow().admin);
    if gw.mode == 1 && gw.host.trim().is_empty() { set_status(h, "Advanced > Settings: enter RD Gateway server name"); return; }
    if gw.mode == 1 && gw.logon == 3 && gw.token.trim().is_empty() { set_status(h, "Advanced > Settings: enter Gateway Access Token"); return; }
    if checked(h, ID_SAVECRED) {
        let (u, pw) = (text(h, ID_USER), text(h, ID_PASS));
        if !u.is_empty() && !pw.is_empty() && !save_cred(&server, &u, &pw) { set_status(h, "Could not save credentials"); }
    }
    persist(h);
    if gw.mode == 1 && gw.logon == 3 {
        // Gateway Access Token: mstscax has no token support -> real mstsc.exe via temp .rdp
        let user = text(h, ID_USER);
        remember(h, &server, &user, gw.host.trim());
        update_cred_btns(h);
        launch_mstsc(h);
        return;
    }
    let i = slider(h) as usize;
    let full = i >= 8;
    let multimon = checked(h, ID_MON);
    let (dw, dh) = if full { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) } else { RES[i] };

    // session window
    let hi = GetModuleHandleW(None).unwrap();
    let mut rc = RECT { left: 0, top: 0, right: dw, bottom: dh };
    let _ = AdjustWindowRect(&mut rc, WS_OVERLAPPEDWINDOW, false);
    let title = format!("{} - rusty-mstsc", server);
    let sess = CreateWindowExW(WINDOW_EX_STYLE(0), w!("RmSession"), &HSTRING::from(title),
        WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT, rc.right - rc.left, rc.bottom - rc.top,
        None, None, Some(hi.into()), None).unwrap();
    let Some((_hw, rdp)) = make_host(sess) else {
        let _ = DestroyWindow(sess);
        set_status(h, "mstscax/atl not available");
        return;
    };
    let mut user = text(h, ID_USER);
    let mut pass = text(h, ID_PASS);
    // blank password: use the saved one if it belongs to this user
    if pass.is_empty() {
        if let Some((u, Some(p))) = read_cred(&server) {
            if user_matches(&user, &u) { if user.is_empty() { user = u; } pass = p; }
        }
    }
    let mut failed: Vec<&'static str> = vec![];

    rdp.set("Server", BSTR::from(host.as_str()), &mut failed);
    if !user.is_empty() { rdp.set("UserName", BSTR::from(user.as_str()), &mut failed); }
    rdp.set("DesktopWidth", dw, &mut failed);
    rdp.set("DesktopHeight", dh, &mut failed);
    rdp.set("ColorDepth", BPP[csel(h, ID_COLOR).clamp(0, 3) as usize], &mut failed);
    if !pass.is_empty() && !rdp.set_password(&pass) { failed.push("password"); }

    if let Some(a) = rdp.newest("AdvancedSettings", 9) {
        if let Some(p) = port { a.set("RDPPort", p as i32, &mut failed); }
        if admin { a.set("ConnectToAdministerServer", true, &mut failed); }
        a.set("EnableCredSspSupport", true, &mut failed);
        a.set("SmartSizing", true, &mut failed);
        a.set("PublicMode", false, &mut failed);
        a.set("AuthenticationLevel", csel(h, ID_AUTH).max(0), &mut failed);
        a.set("AudioCaptureRedirectionMode", checked(h, ID_MIC), &mut failed);
        // WebAuthn: no control property; mstsc loads the in-box plugin by path
        if checked(h, ID_WEBAUTHN) {
            let dll = sys_exe("webauthn.dll");
            if dll.exists() { a.set("PluginDlls", BSTR::from(dll.to_string_lossy().as_ref()), &mut failed); }
            else { failed.push("WebAuthn (webauthn.dll missing)"); }
        }
        a.set("RedirectClipboard", checked(h, ID_CLIP), &mut failed);
        a.set("RedirectDrives", checked(h, ID_DRIVES), &mut failed);
        a.set("RedirectPrinters", checked(h, ID_PRINT), &mut failed);
        a.set("RedirectSmartCards", checked(h, ID_SMART), &mut failed);
        a.set("DisplayConnectionBar", checked(h, ID_BAR), &mut failed);
        a.set("BitmapPeristence", checked(h, ID_BMP) as i32, &mut failed); // sic: API typo
        a.set("EnableAutoReconnect", checked(h, ID_RECON), &mut failed);
        a.set("NetworkConnectionType", NETTYPE[csel(h, ID_PERF).clamp(0, 6) as usize], &mut failed);
        // performance flags: bit set = feature DISABLED, except font smoothing 0x80 / composition 0x100 = enabled
        let mut f = 0i32;
        if !checked(h, ID_F0) { f |= 0x1; }
        if !checked(h, ID_F0 + 3) { f |= 0x2; }
        if !checked(h, ID_F0 + 4) { f |= 0x4; }
        if !checked(h, ID_F0 + 5) { f |= 0x8; }
        if checked(h, ID_F0 + 1) { f |= 0x80; }
        if checked(h, ID_F0 + 2) { f |= 0x100; }
        a.set("PerformanceFlags", f, &mut failed);
    } else { failed.push("AdvancedSettings"); }
    if let Some(sec) = rdp.newest("SecuredSettings", 3) {
        sec.set("AudioRedirectionMode", csel(h, ID_AUDIO).max(0), &mut failed);
        sec.set("KeyboardHookMode", csel(h, ID_KEYB).max(0), &mut failed);
    } else { failed.push("SecuredSettings"); }
    if multimon && !rdp.set_multimon(true) { failed.push("UseMultimon"); }
    if full { rdp.set("FullScreen", true, &mut failed); }

    // RD Gateway
    if gw.mode != 2 {
        if let Some(t) = rdp.newest("TransportSettings", 4) {
            if gw.mode == 0 {
                t.set("GatewayProfileUsageMethod", 0i32, &mut failed);
            } else {
                t.set("GatewayUsageMethod", if gw.bypass { 2i32 } else { 1i32 }, &mut failed);
                t.set("GatewayProfileUsageMethod", 1i32, &mut failed);
                t.set("GatewayHostname", BSTR::from(gw.host.trim()), &mut failed);
            }
            t.set("GatewayCredsSource", CREDSRC[gw.logon.clamp(0, 3) as usize], &mut failed);
            if gw.share { t.set("GatewayCredSharing", 1i32, &mut failed); }
        } else {
            let _ = DestroyWindow(sess);
            set_status(h, "RD Gateway not supported by this control");
            return;
        }
    }
    // event sink
    let id = ST.with(|s| { let mut s = s.borrow_mut(); s.next_id += 1; s.next_id });
    let mut cp_out = None;
    let mut cookie = 0u32;
    let sink: IDispatch = Sink { hwnd: h.0 as isize, sid: id }.into();
    if let Ok(cpc) = rdp.0.cast::<IConnectionPointContainer>() {
        if let Ok(cp) = cpc.FindConnectionPoint(&GUID::from_u128(IID_EVENTS)) {
            let unk: IUnknown = sink.cast().unwrap();
            if let Ok(c) = cp.Advise(&unk) { cookie = c; cp_out = Some(cp); }
        }
    }
    ST.with(|s| s.borrow_mut().sessions.push(Session { id, win: sess, rdp: rdp.clone(), cp: cp_out, cookie,
        server: server.clone(), dynres: !multimon, last: (0, 0), retries: 0 }));
    remember(h, &server, &user, if gw.mode == 1 { gw.host.trim() } else { "" });
    update_cred_btns(h);
    match rdp.call("Connect") {
        Ok(_) => {
            let _ = ShowWindow(sess, if full { SW_SHOWMAXIMIZED } else { SW_SHOW });
            let _ = ShowWindow(h, SW_MINIMIZE); // restore it from the taskbar to open another session
            let msg = if failed.is_empty() { format!("Connecting to {server}") } else { format!("Not applied: {}", failed.join(", ")) };
            set_status(h, &msg);
        }
        Err(e) => { disconnect(h, id); set_status(h, &format!("Connect failed: {e}")); }
    }
}

unsafe fn show_main(h: HWND) {
    let _ = ShowWindow(h, if IsIconic(h).as_bool() { SW_RESTORE } else { SW_SHOW });
    let _ = SetForegroundWindow(h);
}

unsafe fn disconnect(h: HWND, id: u32) {
    // remove first: calls below can re-enter the message loop
    let Some((x, none_left)) = ST.with(|s| {
        let mut s = s.borrow_mut();
        let i = s.sessions.iter().position(|x| x.id == id)?;
        let x = s.sessions.remove(i);
        Some((x, s.sessions.is_empty()))
    }) else { return };
    if let Some(cp) = &x.cp { let _ = cp.Unadvise(x.cookie); }
    if x.rdp.get_i32("Connected") != 0 { let _ = x.rdp.call("Disconnect"); }
    let _ = DestroyWindow(x.win);
    if none_left { show_main(h); }
}
unsafe fn disconnect_all(h: HWND) {
    for id in ST.with(|s| s.borrow().sessions.iter().map(|x| x.id).collect::<Vec<_>>()) { disconnect(h, id); }
}
// session window close button
unsafe fn close_session(h: HWND, win: HWND) {
    let Some((id, rdp, server)) = ST.with(|s| s.borrow().sessions.iter().find(|x| x.win == win)
        .map(|x| (x.id, x.rdp.clone(), x.server.clone()))) else { return };
    if rdp.get_i32("Connected") == 1 {
        let msg = HSTRING::from(format!("Disconnect from {server}?\n\nPrograms keep running on the remote computer."));
        if MessageBoxW(Some(win), &msg, w!("rusty-mstsc"), MB_OKCANCEL | MB_ICONQUESTION) != IDOK { return; }
    }
    disconnect(h, id);
    set_status(h, "Idle");
}
// true = OK to close the application
unsafe fn confirm_exit(h: HWND) -> bool {
    let n = ST.with(|s| s.borrow().sessions.len());
    if n == 0 { return true; }
    show_main(h); // box must be visible even if launcher is minimized
    let msg = HSTRING::from(format!("{n} active session(s). Disconnect all and close?"));
    MessageBoxW(Some(h), &msg, w!("rusty-mstsc"), MB_OKCANCEL | MB_ICONQUESTION) == IDOK
}

unsafe fn on_event(h: HWND, sid: u32, ev: i32, arg: i32) {
    let Some((win, server)) = ST.with(|s| s.borrow().sessions.iter().find(|x| x.id == sid)
        .map(|x| (x.win, x.server.clone()))) else { return };
    match ev {
        // 3 LoginComplete, 5 EnterFullScreen, 6 LeaveFullScreen
        3 | 5 | 6 => { SetTimer(Some(win), TIMER_RESIZE, 600, None); }
        4 | 10 => {
            disconnect(h, sid);
            let msg = if ev == 4 { format!("Disconnected: {}", reason_text(arg)) } else { format!("Fatal error: {arg}") };
            set_status(h, &msg);
            // main window may be minimized behind other sessions: show errors
            if ev == 10 || arg > 3 {
                show_main(h);
                MessageBoxW(Some(h), &HSTRING::from(format!("{server}\n\n{msg}")), w!("rusty-mstsc"), MB_OK | MB_ICONWARNING);
            }
        }
        _ => {}
    }
}

// ================= command line: [file.rdp] [/v:host[:port]] [/f] [/admin] =================
unsafe fn apply_cli(h: HWND) {
    let (mut file, mut server, mut full, mut admin) = (None, None, false, false);
    for a in std::env::args().skip(1) {
        let l = a.to_ascii_lowercase();
        if l.starts_with("/v:") { server = Some(a[3..].to_string()); }
        else if l == "/f" { full = true; }
        else if l == "/admin" { admin = true; }
        else if !a.starts_with('/') { file = Some(a); }
    }
    let mut go = false;
    if let Some(f) = file {
        if !rdp_load_path(h, f) { return; }
        go = true;
    }
    if let Some(v) = server {
        if !go {
            // known host: apply its history. Unknown host: keep the configured gateway.
            match ST.with(|s| s.borrow().hist.iter().find(|x| x.server.eq_ignore_ascii_case(&v)).cloned()) {
                Some(e) => apply_hist(h, &e),
                None => set_text(h, ID_USER, ""),
            }
        }
        set_text(h, ID_SERVER, &v);
        set_text(h, ID_PASS, "");
        update_cred_btns(h);
        go = true;
    }
    if full { set_slider(h, 8); ST.with(|s| s.borrow_mut().no_persist = true); }
    if admin { ST.with(|s| s.borrow_mut().admin = true); }
    if go { let _ = PostMessageW(Some(h), WM_COMMAND, WPARAM(ID_CONNECT as usize), LPARAM(0)); }
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_CREATE => { ST.with(|s| s.borrow_mut().main = h); create_controls(h); LRESULT(0) }
        WM_RDP_EVENT => { on_event(h, (w.0 >> 16) as u32, (w.0 & 0xffff) as i32, l.0 as i32); LRESULT(0) }
        WM_UPDATE_AVAIL => { on_update_avail(h); LRESULT(0) }
        WM_UPDATE_READY => { apply_update(h); LRESULT(0) }
        WM_UPDATE_FAIL => { set_status(h, "Update failed (download or checksum)"); LRESULT(0) }
        WM_SESS_CLOSE => { close_session(h, HWND(w.0 as *mut c_void)); LRESULT(0) }
        WM_CLOSE => {
            if confirm_exit(h) { persist(h); let _ = DestroyWindow(h); }
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC => match hdr_color(w, l) { Some(r) => r, None => DefWindowProcW(h, m, w, l) },
        WM_NOTIFY => {
            // The tab control sends this when the user clicks a different tab
            let nm = &*(l.0 as *const NMHDR);
            if nm.idFrom == ID_TAB as usize && nm.code == TCN_SELCHANGE as u32 {
                let n = SendMessageW(ctl(h, ID_TAB), TCM_GETCURSEL, None, None).0;
                show_page(h, n.max(0) as usize);
            }
            LRESULT(0)
        }
        WM_HSCROLL => { update_size_lbl(h); LRESULT(0) }
        WM_COMMAND => {
            let (id, note) = ((w.0 & 0xffff) as isize, ((w.0 >> 16) & 0xffff) as u32);
            match id {
                // Enter (IsDialogMessage sends IDOK = 1, which is also ID_SERVER; combo never notifies 0)
                1 if note == 0 => connect(h),
                ID_CONNECT => connect(h),
                ID_CREDEDIT => edit_cred(h),
                ID_CREDDEL => delete_cred(h),
                ID_GWSET => gw_dialog(h),
                ID_OPEN => rdp_load(h),
                ID_SAVE => rdp_save(h, false),
                ID_SAVEAS => rdp_save(h, true),
                ID_PERF if note == 1 => apply_preset(h, csel(h, ID_PERF).max(0) as usize),
                ID_USER if note == 0x300 => update_cred_btns(h), // EN_CHANGE
                ID_SERVER => match note {
                    1 => hist_pick(h),  // CBN_SELCHANGE
                    5 => update_cred_btns(h), // CBN_EDITCHANGE
                    _ => {}
                },
				ID_LINK => {
                    let u = HSTRING::from(GITHUB_URL);
                    ShellExecuteW(None, w!("open"), &u, None, None, SW_SHOWNORMAL);
                },
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => { disconnect_all(h); PostQuitMessage(0); LRESULT(0) }
        _ => DefWindowProcW(h, m, w, l),
    }
}

// Bring the window to the front, even when Windows blocks focus changes
unsafe fn bring_to_front(h: HWND) {
    let _ = ShowWindow(h, SW_SHOW);
    // Borrow focus permission from the window that is currently in front
    let fg_thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
    let me = GetCurrentThreadId();
    let attached = fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, true).as_bool();
    // Briefly make the window "always on top", then turn that off again, so it ends up above other windows
    let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
    let _ = SetForegroundWindow(h);
    let _ = SetWindowPos(h, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
    if attached { let _ = AttachThreadInput(me, fg_thread, false); }
}

fn main() -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        cfg_load();
        sweep_temps();
        let dc = GetDC(None);
        DPI.store(GetDeviceCaps(Some(dc), LOGPIXELSX).max(96), std::sync::atomic::Ordering::Relaxed);
        ReleaseDC(None, dc);
        ST.with(|s| { let mut s = s.borrow_mut(); if s.update.is_empty() { s.update = DEFAULT_UPDATE_SRC.into(); } });
        let hi = GetModuleHandleW(None)?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc), hInstance: hi.into(), lpszClassName: w!("RustyMstsc"),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as isize as *mut _),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let swc = WNDCLASSW {
            lpfnWndProc: Some(sess_proc), hInstance: hi.into(), lpszClassName: w!("RmSession"),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            ..Default::default()
        };
        RegisterClassW(&swc);
        // fixed-size dialog look, client 408x500
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut rc = RECT { left: 0, top: 0, right: sc(408), bottom: sc(522) };
        let _ = AdjustWindowRect(&mut rc, style, false);
        // Ask Windows for the usable screen area (excludes the taskbar)
        let mut work = RECT::default();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0,
            Some(&mut work as *mut RECT as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)).is_err()
        {
            // Fallback: if that fails, use the whole primary screen
            work = RECT {
                left: 0, top: 0,
                right: GetSystemMetrics(SM_CXSCREEN),
                bottom: GetSystemMetrics(SM_CYSCREEN),
            };
        }

        // Window size, then the position that centers it in the work area
        let (ww, wh) = (rc.right - rc.left, rc.bottom - rc.top);
        let x = work.left + (work.right - work.left - ww) / 2;
        let y = work.top + (work.bottom - work.top - wh) / 2;

        let main_hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), w!("RustyMstsc"), w!("rusty-mstsc"),
            style | WS_VISIBLE, x, y, ww, wh,
            None, None, Some(hi.into()), None)?;
        // last-used settings and computer
        let ui = ST.with(|s| s.borrow().ui.clone());
        ui_apply(main_hwnd, &ui);
        if let Some(e) = ST.with(|s| s.borrow().hist.first().cloned()) {
            set_text(main_hwnd, ID_SERVER, &e.server);
            set_text(main_hwnd, ID_USER, &e.user);
        }
        update_cred_btns(main_hwnd);
        let focus = if text(main_hwnd, ID_USER).is_empty() { ID_SERVER } else { ID_PASS };
        let _ = SetFocus(Some(ctl(main_hwnd, focus)));
        apply_cli(main_hwnd);
        // cleanup previous exe after update, then background update check
        if let Ok(cur) = std::env::current_exe() { let _ = std::fs::remove_file(format!("{}.old", cur.display())); }
        let src = ST.with(|s| s.borrow().update.clone());
        if !src.is_empty() && src != "off" {
            let hw = main_hwnd.0 as isize;
            std::thread::spawn(move || check_update(hw, src));
        }
        let _ = bring_to_front(main_hwnd);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            if select_all_key(&msg) { continue; }
            let root = GetAncestor(msg.hwnd, GA_ROOT);
            // dialog keys only for the launcher: session windows get Tab/Enter/Esc untouched
            if root != main_hwnd || !IsDialogMessageW(root, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    cleanup_temps();
    Ok(())
}