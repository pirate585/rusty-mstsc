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
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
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
struct Sink { hwnd: isize }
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
            let _ = PostMessageW(Some(HWND(self.hwnd as *mut c_void)), WM_RDP_EVENT, WPARAM(id as usize), LPARAM(arg as isize));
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

struct State {
    main: HWND,
    sess: HWND,
    panels: Vec<HWND>,
    rdp: Option<Disp>,
    cp: Option<IConnectionPoint>,
    cookie: u32,
    hist: Vec<Hist>,
    cur_file: Option<String>,
    gw: GwCfg,
    sign: String,
    update: String,
    fonts: (HFONT, HFONT),
}
thread_local! {
    static ST: RefCell<State> = RefCell::new(State {
        main: HWND::default(), sess: HWND::default(), panels: vec![], rdp: None, cp: None, cookie: 0,
        hist: vec![], cur_file: None, gw: GwCfg::default(), sign: String::new(), update: String::new(), fonts: (HFONT::default(), HFONT::default()) });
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

unsafe fn mk(parent: HWND, cls: &str, txt: &str, style: u32, x: i32, y: i32, w: i32, h: i32, id: isize) -> HWND {
    let hi = GetModuleHandleW(None).unwrap();
    let edge = cls == "EDIT" || cls == "COMBOBOX";
    let c = CreateWindowExW(
        if edge && cls == "EDIT" { WS_EX_CLIENTEDGE } else { WINDOW_EX_STYLE(0) },
        &HSTRING::from(cls), &HSTRING::from(txt),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style),
        x, y, w, h, Some(parent), Some(HMENU(id as *mut _)), Some(hi.into()), None,
    ).unwrap();
    SendMessageW(c, WM_SETFONT, Some(WPARAM(GetStockObject(DEFAULT_GUI_FONT).0 as usize)), Some(LPARAM(1)));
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
    let f1 = CreateFontW(-18, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
    let f2 = CreateFontW(-28, 0, 0, 0, 700, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
    let a = mk(h, "STATIC", "Remote Desktop", 0, 20, 10, 370, 24, ID_H1);
    let b = mk(h, "STATIC", "rusty-mstsc", 0, 20, 34, 370, 40, ID_H2);
    SendMessageW(a, WM_SETFONT, Some(WPARAM(f1.0 as usize)), Some(LPARAM(1)));
    SendMessageW(b, WM_SETFONT, Some(WPARAM(f2.0 as usize)), Some(LPARAM(1)));
    ST.with(|s| s.borrow_mut().fonts = (f1, f2));

    // tab control
    let tab = mk(h, "SysTabControl32", "", (WS_CLIPSIBLINGS | WS_TABSTOP).0, 6, 84, 396, 368, ID_TAB);
    for (i, t) in ["General", "Display", "Local Resources", "Experience", "Advanced"].iter().enumerate() {
        let mut w = wide(t);
        let item = TCITEMW { mask: TCIF_TEXT, pszText: PWSTR(w.as_mut_ptr()), ..Default::default() };
        SendMessageW(tab, TCM_INSERTITEMW, Some(WPARAM(i)), Some(LPARAM(&item as *const _ as isize)));
    }
    let mut panels = vec![];
    for _ in 0..5 {
        let p = CreateWindowExW(WINDOW_EX_STYLE(0), w!("RmPanel"), w!(""),
            WS_CHILD | WS_CLIPCHILDREN, PX, PY, PW, PH, Some(h), None, Some(hi.into()), None).unwrap();
        panels.push(p);
    }
    ST.with(|s| s.borrow_mut().panels = panels.clone());
    let (auto, pw, chk, grp, dl) = (0x80u32, 0x20u32, 3u32, 7u32, 3u32 | WS_VSCROLL.0);
    let t = WS_TABSTOP.0;

    // ---- General ----
    let p = panels[0];
    mk(p, "BUTTON", "Logon settings", grp, 8, 4, 364, 168, 0);
    mk(p, "STATIC", "Enter the name of the remote computer.", 0, 24, 22, 340, 18, 0);
    mk(p, "STATIC", "Computer:", 0, 24, 54, 70, 18, 0);
    mk(p, "COMBOBOX", "", 2 | 0x40 | WS_VSCROLL.0 | t, 100, 50, 262, 220, ID_SERVER);
    mk(p, "STATIC", "User name:", 0, 24, 84, 70, 18, 0);
    mk(p, "EDIT", "", auto | t, 100, 80, 262, 22, ID_USER);
    mk(p, "STATIC", "Password:", 0, 24, 114, 70, 18, 0);
    mk(p, "EDIT", "", auto | pw | t, 100, 110, 262, 22, ID_PASS);
    mk(p, "BUTTON", "Allow me to save credentials", chk | t, 24, 140, 330, 20, ID_SAVECRED);
    mk(p, "BUTTON", "Connection settings", grp, 8, 184, 364, 100, 0);
    mk(p, "STATIC", "Save the current connection settings to an RDP file or open a saved connection.", 0, 24, 204, 340, 34, 0);
    mk(p, "BUTTON", "Save", t, 24, 248, 100, 24, ID_SAVE);
    mk(p, "BUTTON", "Save As...", t, 134, 248, 100, 24, ID_SAVEAS);
    mk(p, "BUTTON", "Open...", t, 244, 248, 100, 24, ID_OPEN);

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
unsafe fn hist_pick(h: HWND) {
    let i = csel(h, ID_SERVER);
    if i < 0 { return; }
    let e = ST.with(|st| st.borrow().hist.get(i as usize).cloned());
    if let Some(e) = e {
        set_text(h, ID_SERVER, &e.server);
        set_text(h, ID_USER, &e.user);
        if !e.gw.is_empty() {
            ST.with(|s| { let mut s = s.borrow_mut(); s.gw.mode = 1; s.gw.host = e.gw.clone(); });
        }
    }
}
// ================= .rdp file =================
fn rdp_read(path: &str) -> Option<String> {
    let b = std::fs::read(path).ok()?;
    if b.starts_with(&[0xFF, 0xFE]) {
        let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(String::from_utf16_lossy(&u))
    } else { Some(String::from_utf8_lossy(&b).into_owned()) }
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
    let Some(p) = file_dialog(h, false) else { return };
    let Some(t) = rdp_read(&p) else { set_status(h, "Cannot read file"); return };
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
    SendMessageW(ctl(h, ID_SLIDER), 0x405, Some(WPARAM(1)), Some(LPARAM(idx)));
    update_size_lbl(h);
    let mode = if gum == 4 || gum == 0 { 2 } else if !gh.is_empty() { 1 } else if gum >= 1 { 0 } else { 2 };
    let logon = if !tok.is_empty() || gcs == 5 { 3 } else { match gcs { 0 => 1, 1 => 2, _ => 0 } };
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.gw = GwCfg { mode, host: gh.clone(), logon, bypass: gum == 2, token: tok.clone(), share };
        s.cur_file = Some(p);
    });
    set_status(h, "Loaded");
}
// Credential Manager entry like mstsc "Remember me": TERMSRV/<host>
fn cred_target(server: &str) -> String {
    let h = server.trim();
    let h = if h.matches(':').count() == 1 { h.split(':').next().unwrap_or(h) } else { h };
    format!("TERMSRV/{}", h)
}
unsafe fn save_cred(server: &str, user: &str, pw: &str) -> bool {
    let target = wide(&cred_target(server));
    let mut u = wide(user);
    let blob: Vec<u8> = pw.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
    let cred = CREDENTIALW {
        Type: CRED_TYPE_DOMAIN_PASSWORD,
        TargetName: PWSTR(target.as_ptr() as *mut u16),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_ptr() as *mut u8,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        UserName: PWSTR(u.as_mut_ptr()),
        ..Default::default()
    };
    CredWriteW(&cred, 0).is_ok()
}
unsafe fn saved_cred_exists(server: &str) -> bool {
    let t = wide(&cred_target(server));
    let mut p: *mut CREDENTIALW = std::ptr::null_mut();
    if CredReadW(PCWSTR(t.as_ptr()), CRED_TYPE_DOMAIN_PASSWORD, Some(0), &mut p).is_ok() {
        CredFree(p as *const c_void);
        true
    } else { false }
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
    let ok = std::fs::write(&path, build_rdp(h, false)).is_ok();
    if ok { ST.with(|s| s.borrow_mut().cur_file = Some(path)); }
    set_status(h, if ok { "Saved" } else { "Save failed" });
}

// token mode: mstscax has no token support -> real mstsc.exe with temp .rdp
unsafe fn launch_mstsc(h: HWND) {
    let p = std::env::temp_dir().join(format!("rusty-mstsc-{}.rdp", std::process::id()));
    if std::fs::write(&p, build_rdp(h, true)).is_err() { set_status(h, "Cannot write temp .rdp"); return; }
    // optional: sign temp .rdp so mstsc skips "Unknown publisher" dialog (config.txt: sign=<SHA256 thumbprint>)
    let sign = ST.with(|s| s.borrow().sign.clone());
    if !sign.is_empty() {
        use std::os::windows::process::CommandExt;
        let r = std::process::Command::new("rdpsign.exe").arg("/sha256").arg(&sign).arg(&p)
            .creation_flags(0x0800_0000).status();
        if !matches!(r, Ok(st) if st.success()) { set_status(h, "rdpsign failed; launching unsigned"); }
    }
    match std::process::Command::new("mstsc.exe").arg(&p).spawn() {
        Ok(_) => set_status(h, "Launched mstsc.exe (token mode)"),
        Err(e) => set_status(h, &format!("mstsc.exe failed: {e}")),
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(20));
        let _ = std::fs::remove_file(p);
    });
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
    let mut rc = RECT { left: 0, top: 0, right: 407, bottom: 494 };
    let _ = AdjustWindowRect(&mut rc, style, false);
    let mut mr = RECT::default();
    let _ = GetWindowRect(main, &mut mr);
    let d = CreateWindowExW(WS_EX_DLGMODALFRAME, w!("RmGwDlg"), w!("RD Gateway Server Settings"), style,
        mr.left + 20, mr.top + 20, rc.right - rc.left, rc.bottom - rc.top, Some(main), None, Some(hi.into()), None).unwrap();

    let (f1, f2) = ST.with(|s| s.borrow().fonts);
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
    let o = std::process::Command::new("curl.exe").args(["-sSfL", "--max-time", "120", "-H", "User-Agent: rusty-mstsc"])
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
    let sha = urls.iter().find(|u| u.to_lowercase().ends_with(".sha256")).cloned().unwrap_or_default();
    if !exe.starts_with("https://") { return; }
    *UPD.lock().unwrap() = Some((ver, exe, sha));
    unsafe { let _ = PostMessageW(Some(HWND(hwnd as *mut c_void)), WM_UPDATE_AVAIL, WPARAM(0), LPARAM(0)); }
}

fn download_update(hwnd: isize, exe: String, sha: String) {
    let ok = (|| -> Option<()> {
        let tmp = std::env::temp_dir().join("rusty-mstsc-update.exe");
        let _ = std::fs::remove_file(&tmp);
        curl_run(&["-o", tmp.to_str()?, &exe])?;
        if !sha.is_empty() {
            let want: String = curl_text(&sha)?.split_whitespace().next()?.to_lowercase();
            let o = std::process::Command::new("certutil.exe").args(["-hashfile", tmp.to_str()?, "SHA256"])
                .creation_flags(0x0800_0000).output().ok()?;
            let out = String::from_utf8_lossy(&o.stdout).into_owned();
            let got: String = out.lines().nth(1)?.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
            if got != want { let _ = std::fs::remove_file(&tmp); return None; }
        }
        Some(())
    })().is_some();
    unsafe {
        let _ = PostMessageW(Some(HWND(hwnd as *mut c_void)), if ok { WM_UPDATE_READY } else { WM_UPDATE_FAIL }, WPARAM(0), LPARAM(0));
    }
}

// swap running exe (rename is allowed while running), start new one, quit
unsafe fn apply_update(h: HWND) {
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
    let msg = format!("rusty-mstsc {} is available (current {}).\n\nDownload and install now? The app will restart.", ver, env!("CARGO_PKG_VERSION"));
    let r = MessageBoxW(Some(h), &HSTRING::from(msg), w!("rusty-mstsc update"), MB_YESNO | MB_ICONINFORMATION);
    if r == IDYES {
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
            LRESULT(0)
        }
        WM_CLOSE => {
            let main = ST.with(|s| s.borrow().main);
            let _ = PostMessageW(Some(main), WM_SESS_CLOSE, WPARAM(0), LPARAM(0));
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

type AxInit = unsafe extern "system" fn() -> BOOL;
type AxGet = unsafe extern "system" fn(HWND, *mut *mut c_void) -> HRESULT;

unsafe fn make_host(parent: HWND) -> Option<(HWND, Disp)> {
    let atl = LoadLibraryW(w!("atl.dll")).ok()?;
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
    disconnect(h);
    let server = text(h, ID_SERVER).trim().to_string();
    if server.is_empty() { set_status(h, "Enter computer name"); return; }
    let gw = ST.with(|s| s.borrow().gw.clone());
    if gw.mode == 1 && gw.host.trim().is_empty() { set_status(h, "Advanced > Settings: enter RD Gateway server name"); return; }
    if gw.mode == 1 && gw.logon == 3 && gw.token.trim().is_empty() { set_status(h, "Advanced > Settings: enter Gateway Access Token"); return; }
    if checked(h, ID_SAVECRED) {
        let (u, pw) = (text(h, ID_USER), text(h, ID_PASS));
        if !u.is_empty() && !pw.is_empty() && !save_cred(&server, &u, &pw) { set_status(h, "Could not save credentials"); }
    }
    if gw.mode == 1 && gw.logon == 3 {
        // Gateway Access Token: mstscax has no token support -> real mstsc.exe via temp .rdp
        let user = text(h, ID_USER);
        remember(h, &server, &user, gw.host.trim());
        launch_mstsc(h);
        return;
    }
    let i = slider(h) as usize;
    let full = i >= 8;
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
    let user = text(h, ID_USER);

    rdp.put("Server", BSTR::from(server.as_str()));
    if !user.is_empty() { rdp.put("UserName", BSTR::from(user.as_str())); }
    rdp.put("DesktopWidth", dw);
    rdp.put("DesktopHeight", dh);
    rdp.put("ColorDepth", BPP[csel(h, ID_COLOR).clamp(0, 3) as usize]);
    let pass = text(h, ID_PASS);
    if !pass.is_empty() && !rdp.set_password(&pass) { set_status(h, "Could not set password (will prompt)"); }

    if let Some(a) = rdp.child("AdvancedSettings") {
        a.put("EnableCredSspSupport", true);
        a.put("SmartSizing", true);
        a.put("PublicMode", false);
        a.put("AuthenticationLevel", csel(h, ID_AUTH).max(0));
        a.put("RedirectClipboard", checked(h, ID_CLIP));
        a.put("RedirectDrives", checked(h, ID_DRIVES));
        a.put("RedirectPrinters", checked(h, ID_PRINT));
        a.put("RedirectSmartCards", checked(h, ID_SMART));
        a.put("AudioRedirectionMode", csel(h, ID_AUDIO).max(0));
        a.put("KeyboardHookMode", csel(h, ID_KEYB).max(0));
        a.put("UseMultimon", checked(h, ID_MON));
        a.put("DisplayConnectionBar", checked(h, ID_BAR));
        a.put("BitmapPeristence", checked(h, ID_BMP)); // sic: API typo
        a.put("EnableAutoReconnect", checked(h, ID_RECON));
        a.put("NetworkConnectionType", NETTYPE[csel(h, ID_PERF).clamp(0, 6) as usize]);
        // performance flags: bit set = feature DISABLED, except font smoothing 0x80 / composition 0x100 = enabled
        let mut f = 0i32;
        if !checked(h, ID_F0) { f |= 0x1; }
        if !checked(h, ID_F0 + 3) { f |= 0x2; }
        if !checked(h, ID_F0 + 4) { f |= 0x4; }
        if !checked(h, ID_F0 + 5) { f |= 0x8; }
        if checked(h, ID_F0 + 1) { f |= 0x80; }
        if checked(h, ID_F0 + 2) { f |= 0x100; }
        a.put("PerformanceFlags", f);
    }
    if full { rdp.put("FullScreen", true); }

    // RD Gateway
    if gw.mode != 2 {
        if let Some(t) = rdp.child("TransportSettings") {
            if gw.mode == 0 {
                t.put("GatewayProfileUsageMethod", 0i32);
            } else {
                t.put("GatewayUsageMethod", if gw.bypass { 2i32 } else { 1i32 });
                t.put("GatewayProfileUsageMethod", 1i32);
                t.put("GatewayHostname", BSTR::from(gw.host.trim()));
            }
            t.put("GatewayCredsSource", CREDSRC[gw.logon.clamp(0, 3) as usize]);
            t.put("GatewayCredSharing", gw.share as i32);
        }
    }
    // event sink
    let mut cp_out = None;
    let mut cookie = 0u32;
    let sink: IDispatch = Sink { hwnd: h.0 as isize }.into();
    if let Ok(cpc) = rdp.0.cast::<IConnectionPointContainer>() {
        if let Ok(cp) = cpc.FindConnectionPoint(&GUID::from_u128(IID_EVENTS)) {
            let unk: IUnknown = sink.cast().unwrap();
            if let Ok(c) = cp.Advise(&unk) { cookie = c; cp_out = Some(cp); }
        }
    }
    ST.with(|s| { let mut s = s.borrow_mut(); s.sess = sess; s.rdp = Some(rdp.clone()); s.cp = cp_out; s.cookie = cookie; });
    remember(h, &server, &user, if gw.mode == 1 { gw.host.trim() } else { "" });
    match rdp.call("Connect") {
        Ok(_) => {
            let _ = ShowWindow(sess, if full { SW_SHOWMAXIMIZED } else { SW_SHOW });
            let _ = ShowWindow(h, SW_HIDE);
        }
        Err(e) => { disconnect(h); set_status(h, &format!("Connect failed: {e}")); }
    }
}

unsafe fn disconnect(h: HWND) {
    let (sess, rdp, cp, ck) = ST.with(|s| {
        let mut s = s.borrow_mut();
        (std::mem::take(&mut s.sess), s.rdp.take(), s.cp.take(), s.cookie)
    });
    if let Some(cp) = cp { let _ = cp.Unadvise(ck); }
    if let Some(r) = rdp { if r.get_i32("Connected") != 0 { let _ = r.call("Disconnect"); } }
    if !sess.0.is_null() { let _ = DestroyWindow(sess); }
    let _ = ShowWindow(h, SW_SHOW);
}

unsafe fn on_event(h: HWND, id: i32, arg: i32) {
    if ST.with(|s| s.borrow().rdp.is_none()) { return; }
    match id {
        4 => { disconnect(h); set_status(h, &format!("Disconnected: {}", reason_text(arg))); }
        10 => { disconnect(h); set_status(h, &format!("Fatal error: {}", arg)); }
        _ => {}
    }
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_CREATE => { ST.with(|s| s.borrow_mut().main = h); create_controls(h); LRESULT(0) }
        WM_RDP_EVENT => { on_event(h, w.0 as i32, l.0 as i32); LRESULT(0) }
        WM_UPDATE_AVAIL => { on_update_avail(h); LRESULT(0) }
        WM_UPDATE_READY => { apply_update(h); LRESULT(0) }
        WM_UPDATE_FAIL => { set_status(h, "Update failed (download or checksum)"); LRESULT(0) }
        WM_SESS_CLOSE => { disconnect(h); set_status(h, "Idle"); LRESULT(0) }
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
                ID_CONNECT => connect(h),
                ID_GWSET => gw_dialog(h),
                ID_OPEN => rdp_load(h),
                ID_SAVE => rdp_save(h, false),
                ID_SAVEAS => rdp_save(h, true),
                ID_PERF if note == 1 => apply_preset(h, csel(h, ID_PERF).max(0) as usize),
                ID_SERVER => match note {
                    1 => hist_pick(h),  // CBN_SELCHANGE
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
        WM_DESTROY => { disconnect(h); PostQuitMessage(0); LRESULT(0) }
        _ => DefWindowProcW(h, m, w, l),
    }
}

fn main() -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        cfg_load();
        ST.with(|s| { let mut s = s.borrow_mut(); if s.update.is_empty() { s.update = DEFAULT_UPDATE_SRC.into(); } });
        let hi = GetModuleHandleW(None)?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc), hInstance: hi.into(), lpszClassName: w!("RustyMstsc"),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as isize as *mut _),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let sc = WNDCLASSW {
            lpfnWndProc: Some(sess_proc), hInstance: hi.into(), lpszClassName: w!("RmSession"),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            ..Default::default()
        };
        RegisterClassW(&sc);
        // fixed-size dialog look, client 408x500
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut rc = RECT { left: 0, top: 0, right: 408, bottom: 522 };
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
        // cleanup previous exe after update, then background update check
        if let Ok(cur) = std::env::current_exe() { let _ = std::fs::remove_file(format!("{}.old", cur.display())); }
        let src = ST.with(|s| s.borrow().update.clone());
        if !src.is_empty() && src != "off" {
            let hw = main_hwnd.0 as isize;
            std::thread::spawn(move || check_update(hw, src));
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let root = GetAncestor(msg.hwnd, GA_ROOT);
            if !IsDialogMessageW(root, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    Ok(())
}