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
use windows::Win32::System::Threading::{AttachThreadInput, CreateMutexW, GetCurrentThreadId};
use windows::Win32::UI::Controls::Dialogs::*;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetKeyState, IsWindowEnabled, SetFocus, VK_A, VK_CONTROL, VK_MENU};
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
const WM_CONNECT_FAIL: u32 = WM_APP + 6; // wparam = session id; text is in CONN_ERR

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
const ID_MIC: isize = 36;
const ID_WEBAUTHN: isize = 37;
// left-side views and the device list (stage 2)
const ID_VIEW_CONNECT: isize = 40;
const ID_VIEW_FAV: isize = 41;
const ID_VIEW_DEV: isize = 42;
const ID_LIST: isize = 43;
const ID_DEV_FAV: isize = 44;
const ID_DEV_DEL: isize = 45;
const ID_SORT: isize = 48;
// stage 4: credentials and gateways
const ID_DEV_EDIT: isize = 54;
const ID_VIEW_CRED: isize = 55;
const ID_VIEW_GW: isize = 56;
const ID_SEARCH: isize = 61;
const ID_HEAD: isize = 62;
const ID_GWSEL: isize = 80;
const ID_SAVECONN: isize = 82;
const ID_SAVEBTN: isize = 83;
const ID_CANCELBTN: isize = 84;
const ID_FRIENDLY: isize = 85;
const ID_GRP_LOGON: isize = 90;
const ID_GRP_GW: isize = 91;
const ID_L_HINT: isize = 92;
const ID_L_COMP: isize = 93;
const ID_L_CRED: isize = 94;
const ID_L_UUSER: isize = 95;
const ID_UPWD_USER: isize = 96;
const ID_L_UPWD: isize = 97;
const ID_UPWD_PASS: isize = 98;
const ID_L_AUTH: isize = 99;
const ID_L_GW: isize = 100;
const ID_L_GWSRV: isize = 102;
const ID_GWSRV: isize = 103;
const ID_L_GWLOGON: isize = 104;
const ID_GWLOGON: isize = 105;
const ID_L_GWTOK: isize = 106;
const ID_GWTOK: isize = 107;
const ID_L_GWUSER: isize = 108;
const ID_GWUSER: isize = 109;
const ID_L_GWPASS: isize = 110;
const ID_GWPASS: isize = 111;
const ID_L_FRIEND: isize = 112;
// the Credentials and Gateway choices that mean the typed-in login or gateway on this form
const CRED_INLINE: u64 = u64::MAX;
const GW_INLINE: u64 = u64::MAX;
const ID_M_CONN: isize = 70;
const ID_M_CFG: isize = 71;
const ID_M_FAV: isize = 72;
const ID_M_DUP: isize = 73;
const ID_M_DEL: isize = 74;
const ID_M_EDIT: isize = 75;
const ID_M_BCONN: isize = 76;
const ID_M_BDEL: isize = 77;
const ID_M_BCLR: isize = 78;
const SINGLE_IDS: [isize; 3] = [ID_DEV_FAV, ID_DEV_DEL, ID_DEV_EDIT];
const LIST_UI: [isize; 4] = [ID_SEARCH, ID_HEAD, ID_SORT, ID_LIST];
const FORM_ID: isize = 500; // first control id of the form dialog; field i uses FORM_ID + i
const GW_LOGON: [&str; 6] = ["Allow me to select later", "Ask for password", "Smart card or Windows Hello for Business", "Gateway Access Token", "Use the selected existing credential", "User name and password"];
// gateway logon 4 = the saved credential picked on the gateway; its password is sent like "Ask for password"
fn credsrc_idx(logon: i32) -> usize { if logon == 4 || logon == 5 { 1 } else { logon.clamp(0, 3) as usize } }
// the saved credential of the device's gateway, for logon 4: (gateway host, user, password)
thread_local! { static DEFAULT_UI: RefCell<String> = RefCell::new(String::new()); }
thread_local! { static GW_CRED: RefCell<(String, String, String)> = RefCell::new(Default::default()); }
// label ids in the form dialog (field i label = LBL_BASE + i)
const LBL_BASE: isize = 520;
// the credential and gateway chosen on the form (0 = none / ask when required)
thread_local! {
    static FORM_CRED: std::cell::Cell<u64> = std::cell::Cell::new(0);
    static FORM_GW: std::cell::Cell<u64> = std::cell::Cell::new(0);
    // the device being edited on the connection form (None = a new connection)
    static EDIT_IDX: std::cell::Cell<Option<usize>> = std::cell::Cell::new(None);
    // the list the device edit came from (1 favorites or 2 devices), so Cancel and Save go back there
    static EDIT_BACK: std::cell::Cell<u8> = std::cell::Cell::new(2);
}
// stage 3: the batch bar (two or more selected) and the single-device buttons (zero or one selected)
const ID_BATCH_LBL: isize = 50;
const ID_BATCH_CONN: isize = 51;
const ID_BATCH_DEL: isize = 52;
const ID_BATCH_CLEAR: isize = 53;
const BATCH_IDS: [isize; 4] = [ID_BATCH_LBL, ID_BATCH_CONN, ID_BATCH_DEL, ID_BATCH_CLEAR];
const IID_NONSCRIPTABLE5: u128 = 0x4F6996D5_D7B1_412C_B0FF_063718566907;
const TIMER_RESIZE: usize = 1;
const TIMER_CONNECT: usize = 2;
const TIMER_FAILS: usize = 3; // failures that arrive together are shown in one box
const TIMER_NET: usize = 4; // checks whether the network address changed
// same layout as the Windows COPYDATASTRUCT (the WM_COPYDATA payload)
#[repr(C)]
struct CopyData { dw_data: usize, cb_data: u32, lp_data: *mut c_void }
const PBT_RESUME_SUSPEND: usize = 0x0007; // WM_POWERBROADCAST wparam: resumed from sleep
const PBT_RESUME_AUTO: usize = 0x0012; // watchdog: the control must connect within CONNECT_TIMEOUT_MS
const CONNECT_TIMEOUT_MS: u32 = 15000;
// failures found off the UI thread: (session id, message), picked up by WM_CONNECT_FAIL
static CONN_ERR: std::sync::Mutex<Vec<(u32, String)>> = std::sync::Mutex::new(Vec::new());
// gateway dialog ids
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

// names for the common Remote Desktop disconnect codes (Microsoft's primary table); unknown codes show the number only
fn reason_text(c: i32) -> String {
    let t = match c {
        0 => "no error",
        1 => "disconnected locally",
        2 => "logged off by user",
        3 => "session ended by server or network",
        260 => "computer name not found (DNS)",
        262 => "not enough memory on this PC",
        264 => "connection not established in time",
        266 => "smart card service not running",
        516 => "cannot connect: remote access off, PC off, or not on the network",
        522 => "smart card reader not detected",
        772 => "connection lost due to network error",
        778 => "no smart card inserted",
        1030 => "security error prevented the connection",
        1032 => "computer name has invalid characters",
        1796 => "cannot connect to the remote computer",
        1800 => "console session already in use",
        2055 => "check user name, domain and password",
        2056 => "licensing error on the remote computer",
        2308 => "connection lost (network problem)",
        2311 => "server certificate is not trusted",
        2312 => "licensing timed out",
        2567 => "user name does not exist",
        2820 => "error prevented the connection",
        2822 => "data encryption error ended the session",
        2823 => "user account disabled",
        2825 => "remote computer requires NLA, which this PC could not use",
        3079 => "logon restricted (time of day)",
        3080 => "decompression failure",
        3335 => "account locked (too many attempts)",
        3337 => "security policy requires a password prompt",
        3590 => "FIPS encryption level not supported",
        3591 => "user account expired",
        3592 => "could not reconnect to the session",
        3593 => "Restricted Administration mode not supported",
        3847 => "password expired",
        3848 => "credentials cannot be sent to the remote computer",
        4103 => "logon time restricted by administrator",
        4104 => "not enough video memory on this PC",
        4359 => "logon limited to certain computers",
        4615 => "password must be changed before first logon",
        4871 => "logon type restricted",
        5127 => "Kerberos user-to-user sign-in required",
        6919 => "certificate expired or invalid (check the clock)",
        7431 => "time difference prevents verifying the computer",
        8711 => "smart card locked",
        9479 => "could not reconnect to applications",
        9732 => "client and server versions do not match",
        50331649 => "user name or password not valid",
        50331660 => "gateway address unreachable or wrong",
        50331661 => "gateway temporarily unavailable",
        50331669 => "user name or password not valid",
        50331672 => "gateway ended the connection",
        50331673 => "gateway administrator ended the connection",
        50331681 => "password expired or must be changed",
        50331698 => "session ended: no input from user",
        50331699 => "session time limit reached",
        _ => "",
    };
    if t.is_empty() { format!("code {c}") } else { format!("{t} (code {c})") }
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

// One saved device = one entry in the list (same idea as the macOS "device").
// Saved on one line in config.txt as: dev=name|user|fav(0/1)|last_connected(unix seconds)|gateway
#[derive(Clone, Default)]
// cred and gwid: id of the linked saved credential / gateway (0 = none)
struct Device { name: String, user: String, fav: bool, last: u64, gw: String, cred: u64, gwid: u64, ui: String, friendly: String, gwi: String, cri: String }

// a saved login (macOS "credential"). The password is DPAPI-encrypted in config.txt.
#[derive(Clone, Default)]
struct SavedCred { id: u64, name: String, user: String, pass: String, mtime: u64 }
// a saved RD gateway (macOS "gateway"). The access token is DPAPI-encrypted in config.txt.
#[derive(Clone, Default)]
struct SavedGw { id: u64, name: String, host: String, logon: i32, bypass: bool, token: String, cred: u64, user: String, pass: String, mtime: u64 }
impl Device {
    fn to_line(&self) -> String {
        format!("{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}", clean_field(&self.name), clean_field(&self.user),
            self.fav as i32, self.last, clean_field(&self.gw), self.cred, self.gwid, clean_field(&self.ui), clean_field(&self.friendly), clean_field(&self.gwi), clean_field(&self.cri))
    }
    fn from_line(v: &str) -> Option<Device> {
        let f: Vec<&str> = v.split('|').collect();
        let name = f.first()?.trim().to_string();
        if name.is_empty() { return None; }
        Some(Device {
            name,
            user: f.get(1).unwrap_or(&"").to_string(),
            fav: f.get(2).is_some_and(|x| *x == "1"),
            last: f.get(3).and_then(|x| x.parse().ok()).unwrap_or(0),
            gw: f.get(4).unwrap_or(&"").to_string(),
            cred: f.get(5).and_then(|x| x.parse().ok()).unwrap_or(0),
            gwid: f.get(6).and_then(|x| x.parse().ok()).unwrap_or(0),
            ui: f.get(7).unwrap_or(&"").to_string(),
            friendly: f.get(8).unwrap_or(&"").to_string(),
            gwi: f.get(9).unwrap_or(&"").to_string(),
            cri: f.get(10).unwrap_or(&"").to_string(),
        })
    }
}
// '|' is the separator in config.txt, so it is removed from stored text
fn clean_field(s: &str) -> String { s.replace(['|', '\n', '\r'], "") }
// a value written into one .rdp line: line breaks would start a new (injected) setting
fn rdp_val(s: &str) -> String { s.replace(['\n', '\r'], "") }
fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// list order: by name or by last connected
#[derive(Clone, Copy, PartialEq)]
enum SortBy { Name, Time }
impl SortBy {
    fn code(self) -> &'static str {
        match self { SortBy::Name => "name", SortBy::Time => "time" }
    }
    // older config files may still say "manual"; those fall back to name order
    fn from_code(s: &str) -> SortBy {
        match s { "time" => SortBy::Time, _ => SortBy::Name }
    }
}

struct Session {
    id: u32,
    win: HWND,
    rdp: Disp,
    cp: Option<IConnectionPoint>,
    cookie: u32,
    server: String,
    user: String,
    via_gw: bool,       // connected through an RD gateway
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
    devices: Vec<Device>,  // the device list (kept in step with hist for now)
    sort_by: SortBy,
    sort_desc: bool,
    view: u8,              // 0 new connection (form), 1 favorites, 2 devices
    shown: Vec<usize>,     // index for each row of the list (devices, credentials or gateways)
    creds: Vec<SavedCred>,
    gws: Vec<SavedGw>,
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
        hist: vec![], devices: vec![], sort_by: SortBy::Name, sort_desc: false, view: 0, shown: vec![], creds: vec![], gws: vec![], cur_file: None, gw: GwCfg::default(), sign: String::new(), update: String::new(),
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

// ================= log file: one file per day in %APPDATA%\rusty-mstsc\logs, 14 days kept (times are UTC) =================
fn log_dir() -> std::path::PathBuf { cfg_path().parent().map(|p| p.join("logs")).unwrap_or_default() }
// civil date from days since 1970-01-01
fn ymd(days: u64) -> (u64, u64, u64) {
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe as i64 + era * 400 + if m <= 2 { 1 } else { 0 };
    (y as u64, m, d)
}
fn log_line(msg: &str) {
    use std::io::Write;
    let dir = log_dir();
    let _ = std::fs::create_dir_all(&dir);
    let secs = now_secs();
    let (y, m, d) = ymd(secs / 86400);
    let path = dir.join(format!("rusty-mstsc-{y:04}-{m:02}-{d:02}.log"));
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let t = secs % 86400;
        let _ = writeln!(f, "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC  {msg}", t / 3600, t / 60 % 60, t % 60);
    }
}
// deletes log files not written for 14 days
fn prune_logs() {
    let Ok(rd) = std::fs::read_dir(log_dir()) else { return };
    let cutoff = std::time::SystemTime::now() - std::time::Duration::from_secs(14 * 86400);
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !(name.starts_with("rusty-mstsc-") && name.ends_with(".log")) { continue; }
        if e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t < cutoff) { let _ = std::fs::remove_file(e.path()); }
    }
}
// the address this PC uses for outside traffic (no packets are sent); it changes when the network changes
fn primary_ip() -> String {
    std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| { s.connect("192.0.2.1:9")?; s.local_addr() })
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "none".into())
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
                "dev" => { if let Some(d) = Device::from_line(v) { st.devices.push(d); } }
                "sort" => st.sort_by = SortBy::from_code(v),
                "sortdesc" => st.sort_desc = v == "1",
                "cred" => st.creds.push(SavedCred { id: g(0).parse().unwrap_or(0), name: g(1), user: g(2),
                    pass: unsafe { dpapi_unhex(&g(3)) }.unwrap_or_default(), mtime: g(4).parse().unwrap_or(0) }),
                "savedgw" => st.gws.push(SavedGw { id: g(0).parse().unwrap_or(0), name: g(1), host: g(2),
                    logon: g(3).parse::<i32>().unwrap_or(0).clamp(0, 5), bypass: g(4) == "1",
                    token: unsafe { dpapi_unhex(&g(5)) }.unwrap_or_default(), cred: g(6).parse().unwrap_or(0),
                    user: g(7), pass: unsafe { dpapi_unhex(&g(8)) }.unwrap_or_default(), mtime: g(9).parse().unwrap_or(0) }),
                _ => {}
            }
        }
        // config from before devices existed: make one device per saved history entry
        if st.devices.is_empty() {
            let migrated: Vec<Device> = st.hist.iter()
                .map(|h| Device { name: h.server.clone(), user: h.user.clone(), gw: h.gw.clone(), ..Default::default() })
                .collect();
            st.devices = migrated;
        }
    });
}
fn cfg_save() {
    let s = ST.with(|st| {
        let st = st.borrow();
        let mut o = String::from("# hist=server|user|gateway\n");
        for h in &st.hist { o += &format!("hist={}|{}|{}\n", clean_field(&h.server), clean_field(&h.user), clean_field(&h.gw)); }
        for d in &st.devices { o += &format!("dev={}\n", d.to_line()); }
        o += &format!("sort={}\nsortdesc={}\n", st.sort_by.code(), st.sort_desc as i32);
        for c in &st.creds { o += &format!("cred={}|{}|{}|{}|{}\n", c.id, clean_field(&c.name), clean_field(&c.user), enc_secret(&c.pass), c.mtime); }
        for g in &st.gws { o += &format!("savedgw={}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n", g.id, clean_field(&g.name), clean_field(&g.host), g.logon, g.bypass as i32, enc_secret(&g.token), g.cred, clean_field(&g.user), enc_secret(&g.pass), g.mtime); }
        if !st.update.is_empty() { o += &format!("update={}\n", clean_field(&st.update)); }
        if !st.sign.is_empty() { o += &format!("sign={}\n", clean_field(&st.sign)); }
        if !st.ui.is_empty() { o += &format!("ui={}\n", clean_field(&st.ui)); }
        if !st.tried.is_empty() { o += &format!("tried={}\n", clean_field(&st.tried)); }
        // last RD Gateway settings; token is DPAPI-encrypted (current Windows user only)
        let g = &st.gw;
        let tok = if g.token.is_empty() { String::new() } else { unsafe { dpapi_hex(&g.token) }.unwrap_or_default() };
        o += &format!("gw={}|{}|{}|{}|{}|{}\n", g.mode, clean_field(&g.host), g.logon, g.bypass as i32, g.share as i32, tok);
        o
    });
    // written to a temporary file, flushed, then renamed over config.txt: a crash mid-save keeps the old file
    let path = cfg_path();
    let tmp = path.with_extension("txt.tmp");
    let saved = (|| -> std::io::Result<()> {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(s.as_bytes())?;
        f.sync_all()?;
        std::fs::rename(&tmp, &path)
    })();
    if saved.is_err() { log_line("could not save config.txt"); }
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
            let hdc = HDC(w.0 as *mut c_void);
            let ctrl = HWND(l.0 as *mut c_void);
            let _ = SetBkMode(hdc, TRANSPARENT);
            if !IsWindowEnabled(ctrl).as_bool() {
                // a greyed-out row: grey text; a greyed-out text box also gets a grey face
                SetTextColor(hdc, COLORREF(GetSysColor(COLOR_GRAYTEXT)));
                let mut cls = [0u16; 32];
                let n = GetClassNameW(ctrl, &mut cls) as usize;
                if String::from_utf16_lossy(&cls[..n]).eq_ignore_ascii_case("edit") {
                    let _ = SetBkMode(hdc, OPAQUE);
                    SetBkColor(hdc, COLORREF(GetSysColor(COLOR_BTNFACE)));
                    return LRESULT(GetSysColorBrush(COLOR_BTNFACE).0 as isize);
                }
            }
            LRESULT(GetSysColorBrush(COLOR_WINDOW).0 as isize)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

const PX: i32 = 166;
const PY: i32 = 112;
const PW: i32 = 384;
const PH: i32 = 460;

unsafe fn create_controls(h: HWND) {
    let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_TAB_CLASSES | ICC_BAR_CLASSES | ICC_LINK_CLASS | ICC_LISTVIEW_CLASSES,
    });
    let hi = GetModuleHandleW(None).unwrap();
    let pc = WNDCLASSW {
        lpfnWndProc: Some(panel_proc), hInstance: hi.into(), lpszClassName: w!("RmPanel"),
        hbrBackground: GetSysColorBrush(COLOR_WINDOW), ..Default::default()
    };
    RegisterClassW(&pc);

    // banner
    let f1 = CreateFontW(-sc(18), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
    let f2 = CreateFontW(-sc(22), 0, 0, 0, 700, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
    let f3 = CreateFontW(-sc(11), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, DEFAULT_QUALITY, 0, w!("MS Shell Dlg 2"));
    ST.with(|s| s.borrow_mut().fonts = (f1, f2, f3));
    let a = mk(h, "STATIC", "Remote Desktop", 0, 8, 8, 150, 22, ID_H1);
    let b = mk(h, "STATIC", "rusty-mstsc", 0, 8, 28, 150, 40, ID_H2);
    SendMessageW(a, WM_SETFONT, Some(WPARAM(f1.0 as usize)), Some(LPARAM(1)));
    SendMessageW(b, WM_SETFONT, Some(WPARAM(f2.0 as usize)), Some(LPARAM(1)));

    // tab control
    let tab = mk(h, "SysTabControl32", "", (WS_CLIPSIBLINGS | WS_TABSTOP).0, 160, 114, 406, 496, ID_TAB);
    for (i, t) in ["General", "Display", "Local Resources", "Experience"].iter().enumerate() {
        let mut w = wide(t);
        let item = TCITEMW { mask: TCIF_TEXT, pszText: PWSTR(w.as_mut_ptr()), ..Default::default() };
        SendMessageW(tab, TCM_INSERTITEMW, Some(WPARAM(i)), Some(LPARAM(&item as *const _ as isize)));
    }
    let mut panels = vec![];
    for _ in 0..4 {
        let p = CreateWindowExW(WS_EX_CONTROLPARENT, w!("RmPanel"), w!(""),
            WS_CHILD | WS_CLIPCHILDREN, sc(PX), sc(PY), sc(PW), sc(PH), Some(h), None, Some(hi.into()), None).unwrap();
        panels.push(p);
    }
    ST.with(|s| s.borrow_mut().panels = panels.clone());
    // move the pages into the tab's display area, so they do not cover the tab headers
    let mut dr = RECT { left: 0, top: 0, right: sc(406), bottom: sc(496) };
    SendMessageW(tab, TCM_ADJUSTRECT, Some(WPARAM(0)), Some(LPARAM(&mut dr as *mut RECT as isize)));
    for p in &panels {
        let _ = MoveWindow(*p, sc(160) + dr.left, sc(114) + dr.top, dr.right - dr.left, dr.bottom - dr.top, true);
    }
    let (chk, grp, dl) = (3u32, 7u32, 3u32 | WS_VSCROLL.0);
    let t = WS_TABSTOP.0;

    // ---- General ----
    // every row keeps its place; rows the current choices do not use are greyed out
    let p = panels[0];
    let ed = 0x80 | 0x0080_0000 | t; // edit box: auto-scroll, border, tab stop
    mk(p, "BUTTON", "Logon settings", grp, 8, 4, 364, 208, ID_GRP_LOGON);
    mk(p, "STATIC", "Enter the name of the remote computer.", 0, 24, 20, 340, 18, ID_L_HINT);
    mk(p, "STATIC", "Computer:", 0, 24, 46, 70, 18, ID_L_COMP);
    mk(p, "COMBOBOX", "", 2 | 0x40 | WS_VSCROLL.0 | t, 100, 42, 262, 220, ID_SERVER);
    mk(p, "STATIC", "Friendly name (optional):", 0, 24, 74, 148, 18, ID_L_FRIEND);
    mk(p, "EDIT", "", ed, 176, 70, 186, 22, ID_FRIENDLY);
    mk(p, "STATIC", "Credentials:", 0, 24, 102, 70, 18, ID_L_CRED);
    mk(p, "COMBOBOX", "", 3 | WS_VSCROLL.0 | t, 100, 98, 262, 160, ID_USER);
    mk(p, "STATIC", "User name:", 0, 24, 130, 70, 18, ID_L_UUSER);
    mk(p, "EDIT", "", ed, 100, 126, 262, 22, ID_UPWD_USER);
    mk(p, "STATIC", "Password:", 0, 24, 158, 70, 18, ID_L_UPWD);
    mk(p, "EDIT", "", ed | 0x20, 100, 154, 262, 22, ID_UPWD_PASS);
    mk(p, "STATIC", "Server authentication:", 0, 24, 186, 130, 18, ID_L_AUTH);
    let c = mk(p, "COMBOBOX", "", dl | t, 160, 182, 202, 100, ID_AUTH);
    combo_fill(c, &["Connect and don't warn me", "Do not connect", "Warn me"], 2);
    mk(p, "BUTTON", "Gateway", grp, 8, 220, 364, 188, ID_GRP_GW);
    mk(p, "STATIC", "Gateway:", 0, 24, 242, 70, 18, ID_L_GW);
    mk(p, "COMBOBOX", "", 3 | WS_VSCROLL.0 | t, 100, 238, 262, 160, ID_GWSEL);
    mk(p, "STATIC", "Server name:", 0, 24, 270, 70, 18, ID_L_GWSRV);
    mk(p, "EDIT", "", ed, 100, 266, 262, 22, ID_GWSRV);
    mk(p, "STATIC", "Logon method:", 0, 24, 298, 70, 18, ID_L_GWLOGON);
    let gl = mk(p, "COMBOBOX", "", 3 | WS_VSCROLL.0 | t, 100, 294, 262, 160, ID_GWLOGON);
    combo_fill(gl, &GW_LOGON, 0);
    mk(p, "STATIC", "Access token:", 0, 24, 326, 70, 18, ID_L_GWTOK);
    mk(p, "EDIT", "", ed | 0x20, 100, 322, 262, 22, ID_GWTOK);
    mk(p, "STATIC", "User name:", 0, 24, 354, 70, 18, ID_L_GWUSER);
    mk(p, "EDIT", "", ed, 100, 350, 262, 22, ID_GWUSER);
    mk(p, "STATIC", "Password:", 0, 24, 382, 70, 18, ID_L_GWPASS);
    mk(p, "EDIT", "", ed | 0x20, 100, 378, 262, 22, ID_GWPASS);
    mk(p, "BUTTON", "Save this connection when connecting", chk | t, 24, 418, 340, 20, ID_SAVECONN);
    general_layout(h);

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

    // bottom row
    mk(h, "STATIC", "", 0, 166, 652, 224, 18, ID_STATUS);
    mk(h, "BUTTON", "Connect", 1 | t, 470, 620, 86, 26, ID_CONNECT);
    mk(h, "BUTTON", "Save", t, 376, 620, 86, 26, ID_SAVEBTN);
    mk(h, "BUTTON", "Cancel", t, 282, 620, 86, 26, ID_CANCELBTN);
    mk(h, "STATIC", &format!("rusty-mstsc v{} - GitHub", env!("CARGO_PKG_VERSION")),
        0x0100, 396, 652, 164, 18, ID_LINK); // SS_NOTIFY: makes the label clickable
    create_list_controls(h);
    set_view(h, 2); // starts on the device list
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
    FORM_CRED.with(|c| c.set(cred_id_for_user(&e.user)));
    FORM_GW.with(|c| c.set(gw_id_for_host(&e.gw)));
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
    for (i, id) in UI_CHECKS.iter().enumerate() { set_check(h, *id, n[2 + i] != 0); }
    for (i, id) in UI_COMBOS.iter().enumerate() { set_csel(h, *id, n[2 + UI_CHECKS.len() + i].max(0)); }
}
// the display, resource and experience settings as one line (also the per-device format)
unsafe fn ui_string(h: HWND) -> String {
    let mut n = vec![slider(h), 0];
    n.extend(UI_CHECKS.iter().map(|id| checked(h, *id) as i32));
    n.extend(UI_COMBOS.iter().map(|id| csel(h, *id)));
    n.extend([ID_MIC, ID_WEBAUTHN].iter().map(|id| checked(h, *id) as i32));
    n.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}
// remember current settings (unless from .rdp//f) and write config
unsafe fn persist(h: HWND) {
    if !ST.with(|s| s.borrow().no_persist) {
        let v = ui_string(h);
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
    // settings that make mstsc start a program, or send the connection elsewhere: never carried over from a file
    let risky = |k: &str| k.starts_with("alternate ") || k.starts_with("shell working") || k.starts_with("remoteapplication") || k == "use redirection server name";
    // never carry over: secrets, port (now in full address), signature (invalid after edit)
    let mut own: std::collections::HashSet<String> =
        ["password 51", "gatewayaccesstoken", "server port", "signature", "signscope"].iter().map(|s| s.to_string()).collect();
    own.extend(new.lines().map(key));
    let mut out = new.to_string();
    for l in old.lines() {
        if l.contains(':') && !own.contains(&key(l)) && !risky(&key(l)) { out += l; out.push('\n'); }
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
    FORM_CRED.with(|c| c.set(0));
    let (mut port, mut ct, mut auto, mut admin) = (0, 0, -1, false);
    let (mut dw, mut dh, mut full) = (0, 0, false);
    let (mut gh, mut gum, mut gcs, mut share, mut tok) = (String::new(), -1i32, -1i32, false, String::new());
    for l in t.lines() {
        let mut it = l.trim().splitn(3, ':');
        let (Some(k), Some(_ty), Some(v)) = (it.next(), it.next(), it.next()) else { continue };
        let n = v.trim().parse::<i32>().unwrap_or(0);
        match k.trim().to_lowercase().as_str() {
            "full address" => set_text(h, ID_SERVER, v),
            "username" => FORM_CRED.with(|c| c.set(cred_id_for_user(v))),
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
    refresh_form_combos(h);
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
    o += &format!("full address:s:{}\nusername:s:{}\n", rdp_val(&text(h, ID_SERVER)), rdp_val(&form_cred(h).map(|c| c.user).unwrap_or_default()));
    let mut has_pw = false;
    let saved = launch && saved_cred_exists(&text(h, ID_SERVER));
    if launch {
        let pw = form_cred(h).map(|c| c.pass).unwrap_or_default();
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
        rdp_val(if gw.mode == 1 { gw.host.trim() } else { "" }), usage, if gw.mode == 1 { 1 } else { 0 },
        CREDSRC[credsrc_idx(gw.logon)], gw.share as i32);
    if launch && gw.mode == 1 && gw.logon == 3 && !gw.token.trim().is_empty() {
        o += &format!("gatewayaccesstoken:s:{}\n", rdp_val(gw.token.trim()));
    }
    o
}
unsafe fn rdp_save(h: HWND, as_new: bool) {
    let g = ST.with(|s| s.borrow().gw.clone());
    if g.mode == 1 && g.logon == 3 {
        let r = msg_box(Some(h),
            &HSTRING::from("The Gateway Access Token will not be saved to the .rdp file.\n\nYou must enter it again each time you connect."),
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

unsafe fn dget(d: HWND, id: isize) -> HWND { GetDlgItem(Some(d), id as i32).unwrap_or_default() }
unsafe fn dtext(d: HWND, id: isize) -> String {
    let mut b = [0u16; 4096];
    let n = GetWindowTextW(dget(d, id), &mut b);
    String::from_utf16_lossy(&b[..n as usize])
}
unsafe fn dchk(d: HWND, id: isize) -> bool { SendMessageW(dget(d, id), BM_GETCHECK, None, None).0 == 1 }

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
    let r = msg_box(Some(h), &HSTRING::from(msg), w!("rusty-mstsc update"), MB_YESNO | MB_ICONINFORMATION);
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
        WM_TIMER if w.0 == TIMER_CONNECT => {
            let _ = KillTimer(Some(h), TIMER_CONNECT);
            let Some((id, rdp, server, via_gw)) = ST.with(|s| s.borrow().sessions.iter().find(|x| x.win == h)
                .map(|x| (x.id, x.rdp.clone(), x.server.clone(), x.via_gw))) else { return LRESULT(0) };
            if rdp.get_i32("Connected") != 1 {
                let what = if via_gw { "the gateway".to_string() } else { server.clone() };
                CONN_ERR.lock().unwrap().push((id, format!("No response from {what} within {} s", CONNECT_TIMEOUT_MS / 1000)));
                let main = ST.with(|s| s.borrow().main);
                let _ = PostMessageW(Some(main), WM_CONNECT_FAIL, WPARAM(id as usize), LPARAM(0));
            }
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

// remembers a connection: the recent-servers history always, the device list only when save_dev is set
unsafe fn remember(h: HWND, server: &str, user: &str, gw: &str, save_dev: bool) {
    let ui = if save_dev { ui_string(h) } else { String::new() };
    let mut friendly = if save_dev { clean_field(text(h, ID_FRIENDLY).trim()) } else { String::new() };
    if save_dev && friendly.is_empty() {
        // another entry already uses this computer name: this one gets a friendly name; the computer name is not changed
        let edit_i = EDIT_IDX.with(|e| e.get());
        let dup = ST.with(|s| s.borrow().devices.iter().enumerate()
            .any(|(i, d)| Some(i) != edit_i && d.name.eq_ignore_ascii_case(server) && !d.user.eq_ignore_ascii_case(user)));
        if dup {
            let label = if user.is_empty() { server.to_string() } else { format!("{user} @ {server}") };
            friendly = clean_field(&label);
            set_text(h, ID_FRIENDLY, &friendly);
            set_status(h, "Same computer name as another entry: a friendly name was added to tell them apart");
        }
    }
    let (fcred, fgw) = (FORM_CRED.with(|c| c.get()), FORM_GW.with(|c| c.get()));
    let cri = if save_dev && fcred == CRED_INLINE { inline_cred_string(h) } else { String::new() };
    let gwi = if save_dev && fgw == GW_INLINE { inline_gw_string(h) } else { String::new() };
    ST.with(|st| {
        let mut st = st.borrow_mut();
        let now = now_secs();
        let (fc, fg) = (FORM_CRED.with(|c| c.get()), FORM_GW.with(|c| c.get()));
        if save_dev {
            let edit = EDIT_IDX.with(|e| e.get()).filter(|&i| i < st.devices.len());
            let pos = edit.or_else(|| st.devices.iter().position(|d| same_device(d, server, user)));
            match pos {
                Some(i) => {
                    let d = &mut st.devices[i];
                    d.name = clean_field(server);
                    d.user = clean_field(user);
                    d.gw = clean_field(gw);
                    d.cred = fc;
                    d.gwid = fg;
                    d.last = now;
                    d.ui = ui.clone();
                    d.friendly = friendly.clone();
                    d.gwi = gwi.clone();
                    d.cri = cri.clone();
                }
                None => st.devices.push(Device {
                    name: clean_field(server), user: clean_field(user), gw: clean_field(gw), last: now,
                    cred: fc, gwid: fg, ui: ui.clone(), friendly: friendly.clone(), gwi: gwi.clone(), cri: cri.clone(), ..Default::default()
                }),
            }
        }
        st.hist.retain(|x| !x.server.eq_ignore_ascii_case(server));
        st.hist.insert(0, Hist { server: server.into(), user: user.into(), gw: gw.into() });
        st.hist.truncate(15);
    });
    cfg_save();
    refresh_hist(h);
    refresh_list(h);
    set_text(h, ID_SERVER, server);
}

// quick test: does the name resolve, and does the port accept a TCP connection within 3 s?
fn reach_check(host: &str, port: u16, gateway: bool) -> std::result::Result<(), String> {
    use std::net::ToSocketAddrs;
    let (what, name_err) = if gateway { ("gateway", "Gateway name not found") } else { ("host", "Host name not found") };
    let addrs: Vec<std::net::SocketAddr> = match (host, port).to_socket_addrs() {
        Ok(a) => a.collect(),
        Err(_) => return Err(format!("{name_err}: {host}")),
    };
    if addrs.is_empty() { return Err(format!("{name_err}: {host}")); }
    let mut last = String::new();
    for a in &addrs {
        match std::net::TcpStream::connect_timeout(a, std::time::Duration::from_secs(3)) {
            Ok(_) => return Ok(()),
            Err(e) => last = e.to_string(),
        }
    }
    Err(format!("Cannot reach {what} {host}:{port} ({last})"))
}

thread_local! {
    static CHOICE: std::cell::Cell<usize> = std::cell::Cell::new(0);
    static CHOICE_DONE: std::cell::Cell<bool> = std::cell::Cell::new(false);
    static DIALOGS: std::cell::Cell<u32> = std::cell::Cell::new(0); // open modal dialogs; failure box waits while > 0
    static FAILS: RefCell<Vec<(String, String, String)>> = RefCell::new(vec![]); // (server, user, message) waiting for the box
    static NET_IP: RefCell<Option<String>> = RefCell::new(None); // last outside-facing address, for change detection
}

// system message box; counts as an open dialog, so the failure box waits for it
unsafe fn msg_box(owner: Option<HWND>, text: &HSTRING, caption: PCWSTR, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    DIALOGS.with(|c| c.set(c.get() + 1));
    let r = MessageBoxW(owner, text, caption, style);
    DIALOGS.with(|c| c.set(c.get() - 1));
    r
}

// window procedure of the failure box: a button or the X closes it and records the choice
unsafe extern "system" fn choice_proc(d: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_COMMAND => {
            let b = (w.0 & 0xffff) as isize;
            if (10..20).contains(&b) {
                CHOICE.with(|c| c.set((b - 10) as usize));
                finish_choice(d);
            }
            LRESULT(0)
        }
        WM_CLOSE => { finish_choice(d); LRESULT(0) }
        WM_CTLCOLORSTATIC => match hdr_color(w, l) { Some(r) => r, None => DefWindowProcW(d, m, w, l) },
        _ => DefWindowProcW(d, m, w, l),
    }
}
unsafe fn finish_choice(d: HWND) {
    CHOICE_DONE.with(|c| c.set(true));
    let _ = DestroyWindow(d);
}

// modal box: a message and up to three buttons; returns the index of the button pressed (the last one if closed)
unsafe fn choice_dialog(main: HWND, title: &str, body: &str, buttons: &[&str]) -> usize {
    let hi = GetModuleHandleW(None).unwrap();
    let wc = WNDCLASSW {
        lpfnWndProc: Some(choice_proc), hInstance: hi.into(), lpszClassName: w!("RmChoice"),
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap(),
        hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as isize as *mut _), ..Default::default()
    };
    RegisterClassW(&wc); // 2nd call fails harmlessly
    let t = WS_TABSTOP.0;
    let style = WS_POPUP | WS_CAPTION | WS_SYSMENU;
    let lines = body.lines().count().max(1) as i32;
    let by = 14 + 17 * lines + 14; // button row, under the text
    let mut rc = RECT { left: 0, top: 0, right: sc(440), bottom: sc(by + 26 + 14) };
    let _ = AdjustWindowRect(&mut rc, style, false);
    let mut mr = RECT::default();
    let _ = GetWindowRect(main, &mut mr);
    let d = CreateWindowExW(WS_EX_DLGMODALFRAME, w!("RmChoice"), &HSTRING::from(title), style,
        mr.left + sc(30), mr.top + sc(40), rc.right - rc.left, rc.bottom - rc.top,
        Some(main), None, Some(hi.into()), None).unwrap();
    mk(d, "STATIC", body, 0, 14, 14, 412, 17 * lines + 4, 9);
    let n = buttons.len() as i32;
    for (i, b) in buttons.iter().enumerate() {
        let x = 440 - 14 - (n - i as i32) * 120 + 10;
        mk(d, "BUTTON", *b, if i == 0 { 1 | t } else { t }, x, by, 110, 26, 10 + i as isize);
    }
    CHOICE.with(|c| c.set(buttons.len() - 1)); // closing the box counts as the last button
    CHOICE_DONE.with(|c| c.set(false));
    DIALOGS.with(|c| c.set(c.get() + 1));
    let _ = EnableWindow(main, false);
    let _ = ShowWindow(d, SW_SHOW);
    let _ = SetFocus(Some(dget(d, 10)));
    let mut msg = MSG::default();
    while !CHOICE_DONE.with(|c| c.get()) && GetMessageW(&mut msg, None, 0, 0).into() {
        if !IsDialogMessageW(d, &msg).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let _ = EnableWindow(main, true);
    let _ = SetForegroundWindow(main);
    DIALOGS.with(|c| c.set(c.get() - 1));
    CHOICE.with(|c| c.get())
}

// one line of advice for a failure message
fn fail_hint(msg: &str) -> &'static str {
    if msg.starts_with("Gateway name not found") { "Check the gateway name, and that VPN or DNS works." }
    else if msg.starts_with("Cannot reach gateway") || msg.contains("gateway address unreachable") { "Check the gateway name, and that port 443 is open." }
    else if msg.contains("gateway") { "Gateway error: check its name, your sign-in and access token." }
    else if msg.starts_with("Host name not found") { "Check the name, and that VPN or DNS works." }
    else if msg.contains("refused") { "Remote Desktop may be off, or the port wrong." }
    else if msg.starts_with("Cannot reach") { "The computer may be off, or a firewall blocks it." }
    else if msg.starts_with("No response") { "Port open, but no session: check NLA or certificate." }
    else if msg.starts_with("Disconnected") || msg.starts_with("Fatal") { "Connection lost: check the network, then Retry." }
    else { "Check the connection settings, then Retry." }
}

// two devices can share a computer name with different users: a device is identified by both
fn same_device(d: &Device, server: &str, user: &str) -> bool {
    d.name.eq_ignore_ascii_case(server) && d.user.eq_ignore_ascii_case(user)
}

// one box for all failures that arrive together; each line names the computer and user
unsafe fn show_failures(h: HWND) {
    let fails: Vec<(String, String, String)> = FAILS.with(|f| std::mem::take(&mut *f.borrow_mut()));
    if fails.is_empty() { return; }
    show_main(h);
    let body = fails.iter().map(|(server, user, msg)| {
        let who = if user.is_empty() { server.clone() } else { format!("{server} ({user})") };
        format!("{who}\r\n{msg}\r\n{}", fail_hint(msg))
    }).collect::<Vec<_>>().join("\r\n\r\n");
    let title = if fails.len() == 1 { "Connection failed" } else { "Connections failed" };
    match choice_dialog(h, title, &body, &["Retry", "Edit connection", "Close"]) {
        0 => {
            for (server, user, _) in &fails { retry_device(h, server, user); }
        }
        1 if fails.len() == 1 => edit_device(h, &fails[0].0, &fails[0].1),
        1 => set_view(h, 2), // several failed: show the device list
        _ => {}
    }
}

// connect again to a saved device with its saved settings; a typed-in connection uses the form as it is
unsafe fn retry_device(h: HWND, server: &str, user: &str) {
    let dev = ST.with(|s| s.borrow().devices.iter().find(|d| same_device(d, server, user)).cloned());
    if let Some(d) = dev {
        EDIT_IDX.with(|e| e.set(None));
        set_check(h, ID_SAVECONN, false);
        apply_device(h, &d);
    }
    connect(h);
}

// open the failed device for editing; a typed-in connection goes to the form
unsafe fn edit_device(h: HWND, server: &str, user: &str) {
    let idx = ST.with(|s| s.borrow().devices.iter().position(|d| same_device(d, server, user)));
    match idx {
        Some(i) => edit_index(h, i),
        None => set_view(h, 0),
    }
}

// a connection that did not work: close it and queue the message; failures that arrive together share one box
unsafe fn connect_failed(h: HWND, id: u32, msg: String) {
    let Some((server, user)) = ST.with(|s| s.borrow().sessions.iter().find(|x| x.id == id).map(|x| (x.server.clone(), x.user.clone()))) else { return };
    disconnect(h, id);
    set_status(h, &msg);
    log_line(&format!("failed: {server} as '{user}': {msg}"));
    FAILS.with(|f| f.borrow_mut().push((server, user, msg)));
    SetTimer(Some(h), TIMER_FAILS, 1200, None);
}

unsafe fn connect(h: HWND) {
    let server = text(h, ID_SERVER).trim().to_string();
    if server.is_empty() { set_status(h, "Enter computer name"); return; }
    let (host, port) = split_port(&server);
    sync_gw(h);
    let gw = ST.with(|s| s.borrow().gw.clone());
    // remember the connection; the device list only when the checkbox is on
    let user_now = form_cred(h).map(|c| c.user).unwrap_or_default();
    remember(h, &server, &user_now, if gw.mode == 1 { gw.host.trim() } else { "" }, checked(h, ID_SAVECONN));
    log_line(&format!("connect {server} as '{user_now}'"));
    let admin = ST.with(|s| s.borrow().admin);
    if gw.mode == 1 && gw.host.trim().is_empty() { set_status(h, "Enter the gateway server name"); return; }
    if gw.mode == 1 && gw.logon == 3 && gw.token.trim().is_empty() { set_status(h, "Enter the gateway access token"); return; }
    if gw.mode == 1 && (gw.logon == 4 || gw.logon == 5) {
        let (gh, gu, gp) = GW_CRED.with(|c| c.borrow().clone());
        if !gu.is_empty() && gh.eq_ignore_ascii_case(gw.host.trim()) { save_cred(gw.host.trim(), &gu, &gp); }
    }
    persist(h);
    if gw.mode == 1 && gw.logon == 3 {
        // Gateway Access Token: mstscax has no token support -> real mstsc.exe via temp .rdp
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
    let (user, pass) = form_cred(h).map(|c| (c.user, c.pass)).unwrap_or_default();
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
            t.set("GatewayCredsSource", CREDSRC[credsrc_idx(gw.logon)], &mut failed);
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
    // without the event connection the app would never learn of a failed connection: refuse to connect
    let sink_ok = cp_out.is_some();
    if !sink_ok {
        ST.with(|s| s.borrow_mut().sessions.push(Session { id, win: sess, rdp: rdp.clone(), cp: cp_out, cookie,
            server: server.clone(), user: user.clone(), via_gw: gw.mode == 1, dynres: !multimon, last: (0, 0), retries: 0 }));
        connect_failed(h, id, "Cannot receive events from the RDP control; not connecting".into());
        return;
    }
    ST.with(|s| s.borrow_mut().sessions.push(Session { id, win: sess, rdp: rdp.clone(), cp: cp_out, cookie,
        server: server.clone(), user: user.clone(), via_gw: gw.mode == 1, dynres: !multimon, last: (0, 0), retries: 0 }));
    update_cred_btns(h);
    match rdp.call("Connect") {
        Ok(_) => {
            let _ = ShowWindow(sess, if full { SW_SHOWMAXIMIZED } else { SW_SHOW });
            // the launcher stays as it is; the new session takes the focus
            let _ = SetForegroundWindow(sess);
            SetTimer(Some(sess), TIMER_CONNECT, CONNECT_TIMEOUT_MS, None);
            SetTimer(Some(h), TIMER_NET, 5000, None);
            {
                // the gateway (port 443) when one is used, otherwise the computer: tested while the control connects
                let (sid, main) = (id, h.0 as isize);
                let target = if gw.mode == 1 {
                    (gw.host.trim().to_string(), 443u16, true)
                } else {
                    let (hh, pp) = split_port(&server);
                    (hh, pp.unwrap_or(3389), false)
                };
                std::thread::spawn(move || {
                    if let Err(e) = reach_check(&target.0, target.1, target.2) {
                        CONN_ERR.lock().unwrap().push((sid, e));
                        unsafe { let _ = PostMessageW(Some(HWND(main as *mut c_void)), WM_CONNECT_FAIL, WPARAM(sid as usize), LPARAM(0)); }
                    }
                });
            }
            let msg = if failed.is_empty() { format!("Connecting to {server}") } else { format!("Not applied: {}", failed.join(", ")) };
            set_status(h, &msg);
        }
        Err(e) => { disconnect(h, id); set_status(h, &format!("Connect failed: {e}")); }
    }
}

// ================= left-side views: device list (stage 2) =================

fn shown_devices(s: &State, view: u8) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..s.devices.len()).filter(|&i| view != 1 || s.devices[i].fav).collect();
    match s.sort_by {
        SortBy::Name => idx.sort_by_key(|&i| device_title(&s.devices[i]).to_lowercase()),
        SortBy::Time => idx.sort_by_key(|&i| std::cmp::Reverse(s.devices[i].last)),
    }
    idx
}

// "5 min ago" for recent connects, the UTC date for older ones (no time-zone lookup needed)
fn ago(last: u64) -> String {
    if last == 0 { return "-".into(); }
    let d = now_secs().saturating_sub(last);
    match d {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", d / 60),
        3600..=86399 => format!("{} h ago", d / 3600),
        86400..=604799 => format!("{} days ago", d / 86400),
        _ => date_utc(last),
    }
}
// days since 1970 -> calendar date (civil-from-days algorithm)
fn date_utc(secs: u64) -> String {
    let z = (secs / 86400) as i64 + 719468;
    let era = z / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400;
    let y = if m <= 2 { y + 1 } else { y };
    format!("{:04}-{:02}-{:02}", y, m, d)
}

// fill the list for the current view, then remember which device each row is
unsafe fn selected_device(h: HWND) -> Option<usize> {
    let _ = h;
    let row = TILES.with(|t| t.borrow().sel.first().copied())?;
    ST.with(|s| s.borrow().shown.get(row).copied())
}

// Connect button or Enter: the form when it is showing, otherwise the selected device
unsafe fn enter_pressed(h: HWND) {
    match cur_view() {
        0 => if EDIT_IDX.with(|e| e.get()).is_some() { save_connection(h) } else { connect(h) },
        1 | 2 => { if selected_rows(h).len() > 1 { batch_connect(h); } else { list_connect(h); } }
        _ => saved_edit(h), // credentials / gateways: Enter edits the selected one
    }
}

// connect to the selected device: its saved settings fill the form, then the normal connect runs
unsafe fn list_connect(h: HWND) {
    let Some(i) = selected_device(h) else { set_status(h, "Select a device first"); return };
    let d = ST.with(|s| s.borrow().devices[i].clone());
    // connect from the list: the list stays on screen, only the form values are filled in
    EDIT_IDX.with(|e| e.set(None));
    set_check(h, ID_SAVECONN, false);
    apply_device(h, &d);
    connect(h);
}

unsafe fn list_fav(h: HWND) {
    let Some(i) = selected_device(h) else { set_status(h, "Select a device first"); return };
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let f = s.devices[i].fav;
        s.devices[i].fav = !f;
    });
    cfg_save();
    refresh_list(h);
}

// removes the device from the list only; saved Credential Manager entries are kept
unsafe fn list_delete(h: HWND) {
    let Some(i) = selected_device(h) else { set_status(h, "Select a device first"); return };
    let name = ST.with(|s| s.borrow().devices[i].name.clone());
    let msg = HSTRING::from(format!("Remove \"{name}\" from the device list?\n\nSaved passwords are kept."));
    if msg_box(Some(h), &msg, w!("rusty-mstsc"), MB_YESNO | MB_ICONQUESTION) != IDYES { return; }
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.devices.remove(i);
        s.hist.retain(|x| !x.server.eq_ignore_ascii_case(&name));
    });
    cfg_save();
    refresh_hist(h);
    refresh_list(h);
    set_status(h, "Device removed");
}

// ================= multi-select and the batch bar (stage 3) =================
// rows the user has selected (Ctrl-click and Shift-click are handled by the list view itself)
unsafe fn selected_devices(h: HWND) -> Vec<usize> {
    let rows = selected_rows(h);
    ST.with(|s| { let s = s.borrow(); rows.iter().filter_map(|&r| s.shown.get(r).copied()).collect::<Vec<usize>>() })
}

// one selection: the single-device buttons; two or more: the batch bar with the count
unsafe fn batch_connect(h: HWND) {
    let idx = selected_devices(h);
    let devs: Vec<Device> = ST.with(|s| { let s = s.borrow(); idx.iter().map(|&i| s.devices[i].clone()).collect() });
    let mut skipped: Vec<String> = vec![];
    let mut started = 0usize;
    for d in devs {
        if !device_has_pw(&d) { skipped.push(d.name.clone()); continue; }
        apply_device(h, &d);
        connect(h);
        started += 1;
    }
    let mut msg = format!("Started {started} session(s)");
    if !skipped.is_empty() { msg += &format!(". Needs a password, connect these one at a time: {}", skipped.join(", ")); }
    set_status(h, &msg);
}

// removes the selected devices after a confirmation; saved passwords are kept
unsafe fn batch_delete(h: HWND) {
    let mut idx = selected_devices(h);
    let n = idx.len();
    if n == 0 { return; }
    let msg = HSTRING::from(format!("Delete {n} devices?\n\nTheir saved settings are removed. Saved passwords are kept."));
    if msg_box(Some(h), &msg, w!("rusty-mstsc"), MB_YESNO | MB_ICONQUESTION) != IDYES { return; }
    idx.sort_unstable_by(|a, b| b.cmp(a)); // highest index first, so the lower ones stay valid
    ST.with(|s| {
        let mut s = s.borrow_mut();
        for &i in &idx {
            let name = s.devices[i].name.clone();
            s.devices.remove(i);
            s.hist.retain(|x| !x.server.eq_ignore_ascii_case(&name));
        }
    });
    cfg_save();
    refresh_hist(h);
    refresh_list(h);
    set_status(h, &format!("Removed {n} device(s)"));
}

fn enc_secret(s: &str) -> String {
    if s.is_empty() { return String::new(); }
    unsafe { dpapi_hex(s) }.unwrap_or_default()
}
fn next_id(s: &State) -> u64 {
    s.creds.iter().map(|c| c.id).chain(s.gws.iter().map(|g| g.id)).max().unwrap_or(0) + 1
}
unsafe fn cur_view() -> u8 { ST.with(|s| s.borrow().view) }

// the saved credential and gateway a device is linked to, if any
fn linked(d: &Device) -> (Option<SavedCred>, Option<SavedGw>) {
    ST.with(|s| {
        let s = s.borrow();
        let c = s.creds.iter().find(|c| d.cred != 0 && c.id == d.cred).cloned();
        let g = s.gws.iter().find(|g| d.gwid != 0 && g.id == d.gwid).cloned();
        (c, g)
    })
}
// fills the form from a device: its user, then its linked credential and gateway
unsafe fn apply_device(h: HWND, d: &Device) {
    apply_hist(h, &Hist { server: d.name.clone(), user: d.user.clone(), gw: d.gw.clone() });
    let ui = if d.ui.is_empty() { ST.with(|s| s.borrow().ui.clone()) } else { d.ui.clone() };
    if !ui.is_empty() { ui_apply(h, &ui); }
    set_text(h, ID_FRIENDLY, &d.friendly);
    let (cred, gw) = linked(d);
    // the typed-in credential and gateway of the device
    inline_fill(h, d);
    if d.cred == CRED_INLINE { FORM_CRED.with(|x| x.set(CRED_INLINE)); }
    if d.gwid == GW_INLINE { FORM_GW.with(|x| x.set(GW_INLINE)); }
    // the device's linked credential and gateway are the choices on the form
    if let Some(c) = &cred { FORM_CRED.with(|x| x.set(c.id)); }
    if let Some(g) = &gw { FORM_GW.with(|x| x.set(g.id)); }
    let gcred = match &gw {
        Some(g) => ST.with(|s| s.borrow().creds.iter().find(|c| g.cred != 0 && c.id == g.cred)
            .map(|c| (g.host.clone(), c.user.clone(), c.pass.clone()))),
        None => None,
    };
    GW_CRED.with(|c| *c.borrow_mut() = gcred.unwrap_or_default());
    update_cred_btns(h);
}
// true when the device can connect without asking for a password
unsafe fn device_has_pw(d: &Device) -> bool {
    if d.cred == CRED_INLINE {
        return d.cri.split_once(',').is_some_and(|(_, p)| !dpapi_unhex(p).unwrap_or_default().is_empty());
    }
    if let (Some(c), _) = linked(d) { return !c.pass.is_empty(); }
    matches!(read_cred(&d.name), Some((u, Some(_))) if user_matches(&d.user, &u))
}

// ---- small form dialog: one row per field, OK and Cancel ----
#[derive(Clone)]
enum Kind { Text(String), Secret(String), Choice(Vec<String>, usize), Check(bool) }
#[derive(Clone)]
struct Field { label: String, kind: Kind, when: Option<(usize, usize)> } // shown only when field j's choice is `want`
thread_local! {
    static FORM_FIELDS: RefCell<Vec<Field>> = RefCell::new(vec![]);
    static FORM_OUT: RefCell<Option<Vec<String>>> = RefCell::new(None);
    static FORM_DONE: std::cell::Cell<bool> = std::cell::Cell::new(false);
    static FORM_REQUIRED: RefCell<Vec<usize>> = RefCell::new(vec![]);
}

// returns the field values as text (choices as their index, checkboxes as 1/0), or None on Cancel
unsafe fn form_dialog(main: HWND, title: &str, fields: Vec<Field>, required: &[usize]) -> Option<Vec<String>> {
    let hi = GetModuleHandleW(None).unwrap();
    let wc = WNDCLASSW {
        lpfnWndProc: Some(form_proc), hInstance: hi.into(), lpszClassName: w!("RmForm"),
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap(),
        hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as isize as *mut _), ..Default::default()
    };
    RegisterClassW(&wc); // 2nd call fails harmlessly
    let n = fields.len() as i32;
    let style = WS_POPUP | WS_CAPTION | WS_SYSMENU;
    let mut rc = RECT { left: 0, top: 0, right: sc(390), bottom: sc(50 + 34 * n) };
    let _ = AdjustWindowRect(&mut rc, style, false);
    let mut mr = RECT::default();
    let _ = GetWindowRect(main, &mut mr);
    let d = CreateWindowExW(WS_EX_DLGMODALFRAME, w!("RmForm"), &HSTRING::from(title), style,
        mr.left + sc(30), mr.top + sc(40), rc.right - rc.left, rc.bottom - rc.top,
        Some(main), None, Some(hi.into()), None).unwrap();

    let t = WS_TABSTOP.0;
    let (auto, pw) = (0x80u32, 0x20u32);
    for (i, f) in fields.iter().enumerate() {
        let y = 14 + 34 * i as i32;
        let id = FORM_ID + i as isize;
        match &f.kind {
            Kind::Text(v) => {
                mk(d, "STATIC", &f.label, 0, 14, y + 4, 120, 18, LBL_BASE + i as isize);
                mk(d, "EDIT", v, auto | t, 140, y, 236, 22, id);
            }
            Kind::Secret(v) => {
                mk(d, "STATIC", &f.label, 0, 14, y + 4, 120, 18, LBL_BASE + i as isize);
                mk(d, "EDIT", v, auto | pw | t, 140, y, 236, 22, id);
            }
            Kind::Choice(items, sel) => {
                mk(d, "STATIC", &f.label, 0, 14, y + 4, 120, 18, LBL_BASE + i as isize);
                let c = mk(d, "COMBOBOX", "", 3 | WS_VSCROLL.0 | t, 140, y, 236, 150, id);
                let refs: Vec<&str> = items.iter().map(|s| s.as_str()).collect();
                combo_fill(c, &refs, *sel);
            }
            Kind::Check(on) => {
                let c = mk(d, "BUTTON", &f.label, 3 | t, 14, y, 362, 20, id);
                SendMessageW(c, BM_SETCHECK, Some(WPARAM(*on as usize)), None);
            }
        }
    }
    let by = 10 + 34 * n;
    mk(d, "BUTTON", "OK", 1 | t, 200, by, 80, 26, 1);
    mk(d, "BUTTON", "Cancel", t, 290, by, 80, 26, 2);

    FORM_FIELDS.with(|f| *f.borrow_mut() = fields);
    FORM_REQUIRED.with(|r| *r.borrow_mut() = required.to_vec());
    form_relayout(d);
    FORM_DONE.with(|c| c.set(false));
    FORM_OUT.with(|o| *o.borrow_mut() = None);
    DIALOGS.with(|c| c.set(c.get() + 1));
    let _ = EnableWindow(main, false);
    let _ = ShowWindow(d, SW_SHOW);
    let _ = SetFocus(Some(dget(d, FORM_ID))); // first field
    let mut msg = MSG::default();
    while !FORM_DONE.with(|c| c.get()) && GetMessageW(&mut msg, None, 0, 0).into() {
        if select_all_key(&msg) { continue; }
        if !IsDialogMessageW(d, &msg).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    DIALOGS.with(|c| c.set(c.get() - 1));
    let _ = EnableWindow(main, true);
    let _ = SetForegroundWindow(main);
    FORM_OUT.with(|o| o.borrow_mut().take())
}
// stacks the visible fields, hides the others, and resizes the dialog to fit
unsafe fn form_relayout(d: HWND) {
    let fields = FORM_FIELDS.with(|f| f.borrow().clone());
    let mut y = 14;
    let mut shown = 0;
    for (i, f) in fields.iter().enumerate() {
        let on = match f.when {
            Some((j, want)) => SendMessageW(dget(d, FORM_ID + j as isize), CB_GETCURSEL, None, None).0 as usize == want,
            None => true,
        };
        let lbl = dget(d, LBL_BASE + i as isize);
        let ctl = dget(d, FORM_ID + i as isize);
        let sw = if on { SW_SHOW } else { SW_HIDE };
        let _ = ShowWindow(lbl, sw);
        let _ = ShowWindow(ctl, sw);
        if !on { continue; }
        match &f.kind {
            Kind::Check(_) => { let _ = MoveWindow(ctl, sc(14), sc(y), sc(362), sc(20), true); }
            Kind::Choice(_, _) => {
                let _ = MoveWindow(lbl, sc(14), sc(y + 4), sc(120), sc(18), true);
                let _ = MoveWindow(ctl, sc(140), sc(y), sc(236), sc(150), true);
            }
            _ => {
                let _ = MoveWindow(lbl, sc(14), sc(y + 4), sc(120), sc(18), true);
                let _ = MoveWindow(ctl, sc(140), sc(y), sc(236), sc(22), true);
            }
        }
        y += 34;
        shown += 1;
    }
    let by = 10 + 34 * shown;
    let _ = MoveWindow(dget(d, 1), sc(200), sc(by), sc(80), sc(26), true);
    let _ = MoveWindow(dget(d, 2), sc(290), sc(by), sc(80), sc(26), true);
    let style = WS_POPUP | WS_CAPTION | WS_SYSMENU;
    let mut rc = RECT { left: 0, top: 0, right: sc(390), bottom: sc(50 + 34 * shown) };
    let _ = AdjustWindowRect(&mut rc, style, false);
    let mut cur = RECT::default();
    let _ = GetWindowRect(d, &mut cur);
    let _ = MoveWindow(d, cur.left, cur.top, rc.right - rc.left, rc.bottom - rc.top, true);
}

unsafe extern "system" fn form_proc(d: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_COMMAND => {
            // CBN_SELCHANGE on a field: show or hide the fields that depend on it
            if ((w.0 >> 16) & 0xffff) == 1 && (w.0 & 0xffff) as isize >= FORM_ID { form_relayout(d); return LRESULT(0); }
            match (w.0 & 0xffff) as isize {
                1 => {
                    // a required field left empty: warn and keep the dialog open
                    let required = FORM_REQUIRED.with(|r| r.borrow().clone());
                    let missing = required.into_iter().find(|&i| dtext(d, FORM_ID + i as isize).trim().is_empty());
                    if let Some(i) = missing {
                        let label = FORM_FIELDS.with(|f| f.borrow()[i].label.clone());
                        msg_box(Some(d), &HSTRING::from(format!("{label} is required.")), w!("rusty-mstsc"), MB_OK | MB_ICONWARNING);
                        let _ = SetFocus(Some(dget(d, FORM_ID + i as isize)));
                        return LRESULT(0);
                    }
                    let v = form_values(d);
                    FORM_OUT.with(|o| *o.borrow_mut() = Some(v));
                    form_close(d);
                }
                2 => form_close(d),
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => { form_close(d); LRESULT(0) }
        WM_CTLCOLORSTATIC => match hdr_color(w, l) { Some(r) => r, None => DefWindowProcW(d, m, w, l) },
        _ => DefWindowProcW(d, m, w, l),
    }
}
unsafe fn form_close(d: HWND) {
    FORM_DONE.with(|c| c.set(true));
    let _ = DestroyWindow(d);
}
unsafe fn form_values(d: HWND) -> Vec<String> {
    let fields = FORM_FIELDS.with(|f| f.borrow().clone());
    let mut out = vec![];
    for (i, f) in fields.iter().enumerate() {
        let id = FORM_ID + i as isize;
        let v = match &f.kind {
            Kind::Text(_) | Kind::Secret(_) => dtext(d, id),
            Kind::Choice(_, _) => SendMessageW(dget(d, id), CB_GETCURSEL, None, None).0.to_string(),
            Kind::Check(_) => (dchk(d, id) as i32).to_string(),
        };
        out.push(v);
    }
    out
}
unsafe fn ask_yes_no(h: HWND, msg: &str) -> bool {
    msg_box(Some(h), &HSTRING::from(msg), w!("rusty-mstsc"), MB_YESNO | MB_ICONQUESTION) == IDYES
}

// ---- editors ----
// credential: name, user name, password. Returns None on Cancel or when name/user are empty.
unsafe fn cred_form(h: HWND, old: Option<&SavedCred>) -> Option<SavedCred> {
    let o = old.cloned().unwrap_or_default();
    let fields = vec![
        Field { label: "Name".into(), kind: Kind::Text(o.name.clone()), when: None },
        Field { label: "User name".into(), kind: Kind::Text(o.user.clone()), when: None },
        Field { label: "Password".into(), kind: Kind::Secret(o.pass.clone()), when: None },
    ];
    let title = if old.is_some() { "Edit credential" } else { "New credential" };
    let v = form_dialog(h, title, fields, &[0, 1])?;
    let name = v[0].trim().to_string();
    let user = v[1].trim().to_string();
    if name.is_empty() || user.is_empty() { set_status(h, "Name and user name are required"); return None; }
    Some(SavedCred { id: o.id, name: clean_field(&name), user: clean_field(&user), pass: v[2].clone(), mtime: now_secs() })
}
// gateway: name, server name, logon method, access token (method 3) or saved credential (method 4), bypass
// gateway: name, server name, logon method, then the field for that method, bypass for local addresses
unsafe fn gw_form(h: HWND, old: Option<&SavedGw>) -> Option<SavedGw> {
    let o = old.cloned().unwrap_or_default();
    let creds = ST.with(|s| s.borrow().creds.clone());
    let mut cred_items = vec!["None".to_string()];
    cred_items.extend(creds.iter().map(|c| c.name.clone()));
    let cred_sel = creds.iter().position(|c| o.cred != 0 && c.id == o.cred).map_or(0, |p| p + 1);
    let fields = vec![
        Field { label: "Name".into(), kind: Kind::Text(o.name.clone()), when: None },
        Field { label: "Server name".into(), kind: Kind::Text(o.host.clone()), when: None },
        Field { label: "Logon method".into(), kind: Kind::Choice(GW_LOGON.iter().map(|s| s.to_string()).collect(), o.logon.clamp(0, 5) as usize), when: None },
        Field { label: "Access token".into(), kind: Kind::Secret(o.token.clone()), when: Some((2, 3)) },
        Field { label: "Credential".into(), kind: Kind::Choice(cred_items, cred_sel), when: Some((2, 4)) },
        Field { label: "User name".into(), kind: Kind::Text(o.user.clone()), when: Some((2, 5)) },
        Field { label: "Password".into(), kind: Kind::Secret(o.pass.clone()), when: Some((2, 5)) },
        Field { label: "Bypass for local addresses".into(), kind: Kind::Check(o.bypass), when: None },
    ];
    let title = if old.is_some() { "Edit gateway" } else { "New gateway" };
    let v = form_dialog(h, title, fields, &[0, 1])?;
    let name = v[0].trim().to_string();
    let host = v[1].trim().to_string();
    if name.is_empty() || host.is_empty() { set_status(h, "Name and server name are required"); return None; }
    let logon = v[2].parse::<i32>().unwrap_or(0).clamp(0, 5);
    let ci: usize = v[4].parse().unwrap_or(0);
    let cred = if logon == 4 && ci > 0 { creds.get(ci - 1).map_or(0, |c| c.id) } else { 0 };
    Some(SavedGw {
        id: o.id, name: clean_field(&name), host: clean_field(&host), logon,
        bypass: v[7] == "1",
        token: if logon == 3 { v[3].trim().to_string() } else { String::new() },
        cred,
        user: if logon == 5 { clean_field(v[5].trim()) } else { String::new() },
        pass: if logon == 5 { v[6].clone() } else { String::new() },
        mtime: now_secs(),
    })
}

// ---- the credential and gateway lists ----
unsafe fn saved_add(h: HWND) {
    if cur_view() == 3 {
        let Some(c) = cred_form(h, None) else { return };
        ST.with(|s| { let mut s = s.borrow_mut(); let id = next_id(&s); s.creds.push(SavedCred { id, ..c }); });
    } else {
        let Some(g) = gw_form(h, None) else { return };
        ST.with(|s| { let mut s = s.borrow_mut(); let id = next_id(&s); s.gws.push(SavedGw { id, ..g }); });
    }
    cfg_save();
    refresh_list(h);
    set_status(h, "Saved");
}
unsafe fn saved_edit(h: HWND) {
    let Some(i) = selected_device(h) else { set_status(h, "Select one first"); return };
    if cur_view() == 3 {
        let old = ST.with(|s| s.borrow().creds[i].clone());
        let Some(c) = cred_form(h, Some(&old)) else { return };
        ST.with(|s| s.borrow_mut().creds[i] = c);
    } else {
        let old = ST.with(|s| s.borrow().gws[i].clone());
        let Some(g) = gw_form(h, Some(&old)) else { return };
        ST.with(|s| s.borrow_mut().gws[i] = g);
    }
    cfg_save();
    refresh_list(h);
    set_status(h, "Saved");
}
// deleting a credential or gateway unlinks it from every device that used it
unsafe fn saved_delete(h: HWND) {
    let Some(i) = selected_device(h) else { set_status(h, "Select one first"); return };
    if cur_view() == 3 {
        let (id, name) = ST.with(|s| { let s = s.borrow(); (s.creds[i].id, s.creds[i].name.clone()) });
        if !ask_yes_no(h, &format!("Delete the credential \"{name}\"?\n\nDevices that use it will have no credential.")) { return; }
        ST.with(|s| {
            let mut s = s.borrow_mut();
            s.creds.remove(i);
            for d in s.devices.iter_mut() { if d.cred == id { d.cred = 0; } }
        });
    } else {
        let (id, name) = ST.with(|s| { let s = s.borrow(); (s.gws[i].id, s.gws[i].name.clone()) });
        if !ask_yes_no(h, &format!("Delete the gateway \"{name}\"?\n\nDevices that use it will connect without a gateway.")) { return; }
        ST.with(|s| {
            let mut s = s.borrow_mut();
            s.gws.remove(i);
            for d in s.devices.iter_mut() { if d.gwid == id { d.gwid = 0; } }
        });
    }
    cfg_save();
    refresh_list(h);
    set_status(h, "Deleted");
}

// device settings: which saved credential and gateway the selected device uses

// Add / Delete buttons do different things on the saved lists
unsafe fn btn_new(h: HWND) { if cur_view() >= 3 { saved_add(h) } else { new_connection(h) } }
unsafe fn btn_del(h: HWND) { if cur_view() >= 3 { saved_delete(h) } else { list_delete(h) } }

unsafe fn sort_changed(h: HWND) {
    let by = match csel(h, ID_SORT) { 1 => SortBy::Time, _ => SortBy::Name };
    ST.with(|s| s.borrow_mut().sort_by = by);
    cfg_save();
    refresh_list(h);
}
unsafe fn btn_edit(h: HWND) { if cur_view() >= 3 { saved_edit(h) } else { device_edit(h) } }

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
    refresh_list(h); // the Live column changes when a session ends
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
        if msg_box(Some(win), &msg, w!("rusty-mstsc"), MB_OKCANCEL | MB_ICONQUESTION) != IDOK { return; }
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
    msg_box(Some(h), &msg, w!("rusty-mstsc"), MB_OKCANCEL | MB_ICONQUESTION) == IDOK
}

unsafe fn on_event(h: HWND, sid: u32, ev: i32, arg: i32) {
    let Some((win, server)) = ST.with(|s| s.borrow().sessions.iter().find(|x| x.id == sid).map(|x| (x.win, x.server.clone()))) else { return };
    match ev {
        // 3 LoginComplete, 5 EnterFullScreen, 6 LeaveFullScreen
        3 | 5 | 6 => {
            if ev == 3 { log_line(&format!("logged in to {server}")); }
            SetTimer(Some(win), TIMER_RESIZE, 600, None);
        }
        4 | 10 => {
            let msg = if ev == 4 { format!("Disconnected: {}", reason_text(arg)) } else { format!("Fatal error: {arg}") };
            log_line(&format!("disconnected {server}: {msg}"));
            if ev == 10 || arg > 3 {
                connect_failed(h, sid, msg); // closes the session and offers Retry
            } else {
                disconnect(h, sid);
                set_status(h, &msg);
            }
        }
        _ => {}
    }
}

// ================= command line: [file.rdp] [/v:host[:port]] [/f] [/admin] =================
unsafe fn apply_cli(h: HWND) {
    apply_args(h, std::env::args().skip(1).collect());
}
// arguments: [file.rdp] [/v:host[:port]] [/f] [/admin]; also used when a second launch hands over its arguments
unsafe fn apply_args(h: HWND, args: Vec<String>) {
    let (mut file, mut server, mut full, mut admin) = (None, None, false, false);
    for a in args {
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
                None => FORM_CRED.with(|c| c.set(0)),
            }
        }
        set_text(h, ID_SERVER, &v);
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
        WM_SIZE => { if w.0 != SIZE_MINIMIZED as usize { layout_main(h); } LRESULT(0) }
        WM_GETMINMAXINFO => {
            let (mw, mh) = main_min_size();
            let mmi = &mut *(l.0 as *mut MINMAXINFO);
            mmi.ptMinTrackSize = POINT { x: mw, y: mh };
            LRESULT(0)
        }
        WM_RDP_EVENT => { on_event(h, (w.0 >> 16) as u32, (w.0 & 0xffff) as i32, l.0 as i32); LRESULT(0) }
        WM_UPDATE_AVAIL => { on_update_avail(h); LRESULT(0) }
        WM_UPDATE_READY => { apply_update(h); LRESULT(0) }
        WM_UPDATE_FAIL => { set_status(h, "Update failed (download or checksum)"); LRESULT(0) }
        WM_SESS_CLOSE => { close_session(h, HWND(w.0 as *mut c_void)); LRESULT(0) }
        WM_CONNECT_FAIL => {
            let id = w.0 as u32;
            let msg = { let mut v = CONN_ERR.lock().unwrap(); v.iter().position(|(i, _)| *i == id).map(|p| v.remove(p).1) };
            // only a session that is still not connected fails; a late result for a working one is ignored
            if let Some(msg) = msg {
                let connected = ST.with(|s| s.borrow().sessions.iter().find(|x| x.id == id).map(|x| x.rdp.get_i32("Connected") == 1));
                if connected == Some(false) { connect_failed(h, id, msg); }
            }
            LRESULT(0)
        }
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
                1 if note == 0 => enter_pressed(h),
                ID_CONNECT => { if cur_view() == 0 { connect(h) } else { enter_pressed(h) } }
                ID_SAVEBTN => save_connection(h),
                ID_CANCELBTN => edit_cancel(h),
                ID_VIEW_CONNECT => set_view(h, 0),
                ID_VIEW_FAV => set_view(h, 1),
                ID_VIEW_DEV => set_view(h, 2),
                ID_DEV_FAV => btn_new(h),
                ID_DEV_DEL => btn_del(h),
                ID_DEV_EDIT => btn_edit(h),
                ID_VIEW_CRED => set_view(h, 3),
                ID_VIEW_GW => set_view(h, 4),
                ID_BATCH_CONN => batch_connect(h),
                ID_BATCH_DEL => batch_delete(h),
                ID_BATCH_CLEAR => clear_selection(h),
                ID_LIST => tile_event(h, note),
                ID_SEARCH if note == 0x300 => refresh_list(h), // EN_CHANGE
                ID_M_CONN => list_connect(h),
                ID_M_CFG => btn_edit(h),
                ID_M_FAV => list_fav(h),
                ID_M_DUP => dup_device(h),
                ID_M_DEL => btn_del(h),
                ID_M_EDIT => btn_edit(h),
                ID_M_BCONN => batch_connect(h),
                ID_M_BDEL => batch_delete(h),
                ID_M_BCLR => clear_selection(h),
                ID_SORT if note == 1 => sort_changed(h), // CBN_SELCHANGE
                ID_OPEN => rdp_load(h),
                ID_SAVE => rdp_save(h, false),
                ID_SAVEAS => rdp_save(h, true),
                ID_PERF if note == 1 => apply_preset(h, csel(h, ID_PERF).max(0) as usize),
                ID_USER if note == 1 => combo_cred_changed(h), // CBN_SELCHANGE
                ID_GWSEL if note == 1 => combo_gw_changed(h),
                ID_GWLOGON if note == 1 => general_layout(h),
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
        WM_TIMER if w.0 == TIMER_FAILS => {
            let _ = KillTimer(Some(h), TIMER_FAILS);
            if DIALOGS.with(|c| c.get()) > 0 {
                SetTimer(Some(h), TIMER_FAILS, 500, None); // a dialog is open: check again shortly
            } else {
                show_failures(h);
            }
            LRESULT(0)
        }
        WM_COPYDATA => {
            // a second launch sent its arguments, one per line
            let cds = &*(l.0 as *const CopyData);
            let bytes = std::slice::from_raw_parts(cds.lp_data as *const u8, cds.cb_data as usize);
            let args: Vec<String> = String::from_utf8_lossy(bytes).split('\n').filter(|a| !a.is_empty()).map(|a| a.to_string()).collect();
            apply_args(h, args);
            show_main(h);
            LRESULT(1)
        }
        WM_POWERBROADCAST if w.0 == PBT_RESUME_AUTO || w.0 == PBT_RESUME_SUSPEND => {
            // after sleep each session gets the connection check again; one that is not connected offers Retry
            log_line("resumed from sleep");
            let wins: Vec<HWND> = ST.with(|s| s.borrow().sessions.iter().map(|x| x.win).collect());
            for sw in wins { SetTimer(Some(sw), TIMER_CONNECT, CONNECT_TIMEOUT_MS, None); }
            LRESULT(1)
        }
        WM_TIMER if w.0 == TIMER_NET => {
            if ST.with(|s| s.borrow().sessions.is_empty()) {
                let _ = KillTimer(Some(h), TIMER_NET);
            } else {
                let now = primary_ip();
                let changed = NET_IP.with(|n| {
                    let mut n = n.borrow_mut();
                    let before = n.replace(now.clone());
                    before.is_some_and(|prev| prev != now)
                });
                if changed {
                    log_line(&format!("network address changed to {now}"));
                    let wins: Vec<HWND> = ST.with(|s| s.borrow().sessions.iter().map(|x| x.win).collect());
                    for sw in wins { SetTimer(Some(sw), TIMER_CONNECT, CONNECT_TIMEOUT_MS, None); }
                }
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
        // one launcher at a time: a second start hands its arguments to the running one and exits
        let _single = CreateMutexW(None, true, w!("Local\\rusty-mstsc-single"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(hw) = FindWindowW(w!("RustyMstsc"), PCWSTR::null()) {
                let args: String = std::env::args().skip(1).collect::<Vec<_>>().join("\n");
                let cds = CopyData { dw_data: 1, cb_data: args.len() as u32, lp_data: args.as_ptr() as *mut c_void };
                SendMessageW(hw, WM_COPYDATA, Some(WPARAM(0)), Some(LPARAM(&cds as *const CopyData as isize)));
                let _ = ShowWindow(hw, SW_RESTORE);
            }
            return Ok(());
        }
        cfg_load();
        prune_logs();
        log_line("started");
        sweep_temps();
        let dc = GetDC(None);
        DPI.store(GetDeviceCaps(Some(dc), LOGPIXELSX).max(96), std::sync::atomic::Ordering::Relaxed);
        ReleaseDC(None, dc);
        ST.with(|s| { let mut s = s.borrow_mut(); if s.update.is_empty() { s.update = DEFAULT_UPDATE_SRC.into(); } });
        let hi = GetModuleHandleW(None)?;
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc), hInstance: hi.into(), lpszClassName: w!("RustyMstsc"),
            hIcon: LoadIconW(Some(hi.into()), PCWSTR(1 as *const u16)).unwrap_or_default(), // app.ico (resource 1)
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as isize as *mut _),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let swc = WNDCLASSW {
            lpfnWndProc: Some(sess_proc), hInstance: hi.into(), lpszClassName: w!("RmSession"),
            hIcon: LoadIconW(Some(hi.into()), PCWSTR(1 as *const u16)).unwrap_or_default(), // same icon for remote sessions
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            ..Default::default()
        };
        RegisterClassW(&swc);
        // fixed-size dialog look, client 408x500
        let style = main_style();
        let mut rc = RECT { left: 0, top: 0, right: sc(580), bottom: sc(676) };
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
        DEFAULT_UI.with(|d| *d.borrow_mut() = ui_string(main_hwnd));
        let ui = ST.with(|s| s.borrow().ui.clone());
        ui_apply(main_hwnd, &ui);
        if let Some(e) = ST.with(|s| s.borrow().hist.first().cloned()) {
            set_text(main_hwnd, ID_SERVER, &e.server);
            FORM_CRED.with(|c| c.set(cred_id_for_user(&e.user)));
        }
        update_cred_btns(main_hwnd);
        let focus = ID_SERVER;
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
            if msg.message == WM_KEYDOWN && msg.wParam.0 == 0x1B && root == main_hwnd && cur_view() == 0 {
                edit_cancel(main_hwnd);
                continue;
            }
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


// ================= tile grid (stage 5: replaces the ListView, same layout as the macOS grid) =================
// notification codes sent from the grid to the main window (high word of WM_COMMAND, id = ID_LIST)
const TN_ACTIVATE: u32 = 1; // double-click: connect (or edit a saved item)
const TN_CHANGED: u32 = 2;  // selection changed
const TN_MENU: u32 = 3;     // right-click: context menu
const TN_STAR: u32 = 4;     // star: toggle favorite
const TN_MORE: u32 = 5;     // the "..." button: context menu

#[derive(Clone, Default)]
struct Tile { title: String, sub: String, fav: bool, heart: bool, rgb: (u8, u8, u8) }
#[derive(Default)]
struct TileSt { items: Vec<Tile>, sel: Vec<usize>, anchor: Option<usize>, scroll: i32, event_row: usize, list: bool }
thread_local! {
    static TILES: RefCell<TileSt> = RefCell::new(TileSt::default());
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

// columns, tile width and tile height for a client width (in pixels)
fn tile_geom(w: i32) -> (usize, i32, i32) {
    let gap = sc(8);
    if TILES.with(|t| t.borrow().list) {
        return (1, (w - 2 * gap).max(1), sc(40)); // saved credentials and gateways: one row each
    }
    let (tw, th) = (sc(190), sc(128));
    ((((w - gap) / (tw + gap)).max(1)) as usize, tw, th)
}

// which tile is under (x, y), and where: 0 body, 1 star, 2 "..." button
fn tile_hit(w: i32, x: i32, y: i32, scroll: i32, n: usize) -> Option<(usize, u8)> {
    let (cols, tw, th) = tile_geom(w);
    let gap = sc(8);
    let (xx, yy) = (x - gap, y + scroll - gap);
    if xx < 0 || yy < 0 { return None; }
    let (step_x, step_y) = (tw + gap, th + gap);
    let (col, row) = ((xx / step_x) as usize, (yy / step_y) as usize);
    if col >= cols { return None; }
    let i = row * cols + col;
    if i >= n { return None; }
    let (lx, ly) = (xx - col as i32 * step_x, yy - row as i32 * step_y);
    if lx >= tw || ly >= th { return None; }
    let list = TILES.with(|t| t.borrow().list);
    let zone = if list {
        if lx >= tw - sc(30) { 2 } else if lx >= tw - sc(70) { 1 } else { 0 }
    } else if ly < sc(26) && lx < sc(26) { 1 } else if ly < sc(26) && lx >= tw - sc(30) { 2 } else { 0 };
    Some((i, zone))
}

// a fixed colour per name, so each device keeps the same thumbnail
fn tile_color(name: &str) -> (u8, u8, u8) {
    const P: [(u8, u8, u8); 6] = [(46, 94, 158), (43, 122, 120), (120, 70, 140), (170, 90, 50), (60, 110, 70), (90, 90, 140)];
    let h = name.bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize));
    P[h % P.len()]
}

fn ellipsize(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() } else { s.chars().take(max.saturating_sub(1)).collect::<String>() + "\u{2026}" }
}

unsafe fn fill_rect(dc: HDC, r: RECT, c: (u8, u8, u8)) {
    let b = CreateSolidBrush(rgb(c.0, c.1, c.2));
    let _ = FillRect(dc, &r, b);
    let _ = DeleteObject(HGDIOBJ(b.0));
}

unsafe fn draw_text(dc: HDC, x: i32, y: i32, s: &str, col: COLORREF) {
    SetTextColor(dc, col);
    let w: Vec<u16> = s.encode_utf16().collect();
    let _ = TextOutW(dc, x, y, &w);
}

unsafe fn paint_tiles(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let mut rc = RECT::default();
    let _ = GetClientRect(hwnd, &mut rc);
    let (w, hgt) = (rc.right - rc.left, rc.bottom - rc.top);
    let _ = FillRect(dc, &rc, GetSysColorBrush(COLOR_WINDOW));
    let (items, sel, scroll, list) = TILES.with(|t| { let t = t.borrow(); (t.items.clone(), t.sel.clone(), t.scroll, t.list) });
    let font = ST.with(|s| s.borrow().fonts.2);
    SelectObject(dc, HGDIOBJ(font.0));
    SetBkMode(dc, TRANSPARENT);
    let heart_font = CreateFontW(-sc(22), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI Symbol"));
    let (cols, tw, th) = tile_geom(w);
    let (gap, thumb) = (sc(8), sc(84));
    let cap = (tw / sc(7)).max(8) as usize;
    for (i, t) in items.iter().enumerate() {
        let x = gap + (i % cols) as i32 * (tw + gap);
        let y = gap + (i / cols) as i32 * (th + gap) - scroll;
        if y + th < 0 || y > hgt { continue; }
        if list {
            // saved credentials and gateways: a plain row, no thumbnail
            draw_text(dc, x + sc(10), y + sc(4), &ellipsize(&t.title, cap), rgb(20, 20, 20));
            draw_text(dc, x + sc(10), y + sc(20), &ellipsize(&t.sub, cap), rgb(110, 110, 110));
            draw_text(dc, x + tw - sc(30), y + sc(10), "\u{2022}\u{2022}\u{2022}", rgb(90, 90, 90));
            if t.heart {
                let (glyph, col) = if t.fav { ("\u{2665}", rgb(214, 48, 49)) } else { ("\u{2661}", rgb(150, 150, 150)) };
                SelectObject(dc, HGDIOBJ(heart_font.0));
                draw_text(dc, x + tw - sc(64), y + sc(2), glyph, col);
                SelectObject(dc, HGDIOBJ(font.0));
            }
        } else {
            let (r, g, b) = t.rgb;
            let dark = ((r as u32 * 80 / 100) as u8, (g as u32 * 80 / 100) as u8, (b as u32 * 80 / 100) as u8);
            // thumbnail: two bands of colour, like a wallpaper
            fill_rect(dc, RECT { left: x, top: y, right: x + tw, bottom: y + thumb / 2 }, t.rgb);
            fill_rect(dc, RECT { left: x, top: y + thumb / 2, right: x + tw, bottom: y + thumb }, dark);
            if t.fav { draw_text(dc, x + sc(6), y + sc(4), "\u{2605}", rgb(255, 210, 60)); }
            draw_text(dc, x + tw - sc(32), y + sc(4), "\u{2022}\u{2022}\u{2022}", rgb(255, 255, 255));
            draw_text(dc, x + sc(4), y + thumb + sc(6), &ellipsize(&t.title, cap), rgb(20, 20, 20));
            draw_text(dc, x + sc(4), y + thumb + sc(24), &ellipsize(&t.sub, cap), rgb(110, 110, 110));
        }
        if sel.contains(&i) {
            let frame = RECT { left: x, top: y, right: x + tw, bottom: y + th };
            let inner = RECT { left: x + 1, top: y + 1, right: x + tw - 1, bottom: y + th - 1 };
            let br = CreateSolidBrush(rgb(0, 120, 215));
            let _ = FrameRect(dc, &frame, br);
            let _ = FrameRect(dc, &inner, br);
            let _ = DeleteObject(HGDIOBJ(br.0));
        }
    }
    let _ = DeleteObject(HGDIOBJ(heart_font.0));
    let _ = EndPaint(hwnd, &ps);
}

unsafe fn repaint_hwnd(hwnd: HWND) { let _ = InvalidateRect(Some(hwnd), None, true); }

// clamps the scroll position, tells the scroll bar, and repaints
unsafe fn set_tile_scroll(hwnd: HWND, want: i32) {
    let mut rc = RECT::default();
    let _ = GetClientRect(hwnd, &mut rc);
    let (w, hgt) = (rc.right - rc.left, rc.bottom - rc.top);
    let (cols, _tw, th) = tile_geom(w);
    let gap = sc(8);
    let n = TILES.with(|t| t.borrow().items.len());
    let content = gap + n.div_ceil(cols) as i32 * (th + gap);
    let s = want.clamp(0, (content - hgt).max(0));
    TILES.with(|t| t.borrow_mut().scroll = s);
    let si = SCROLLINFO {
        cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
        fMask: SIF_ALL,
        nMin: 0,
        nMax: content,
        nPage: hgt.max(0) as u32,
        nPos: s,
        ..Default::default()
    };
    SetScrollInfo(hwnd, SB_VERT, &si, true);
    repaint_hwnd(hwnd);
}

// tells the main window about a grid event; the code goes in the high word of WM_COMMAND
unsafe fn tile_notify(code: u32) {
    let main = ST.with(|s| s.borrow().main);
    let _ = PostMessageW(Some(main), WM_COMMAND, WPARAM((ID_LIST as usize) | ((code as usize) << 16)), LPARAM(0));
}

// Ctrl-click toggles one tile, Shift-click selects a range from the last click, a plain click selects one
fn select_click(row: usize, shift: bool, ctrl: bool) {
    TILES.with(|t| {
        let mut t = t.borrow_mut();
        match (shift, ctrl, t.anchor) {
            (true, _, Some(a)) => { let (lo, hi) = (a.min(row), a.max(row)); t.sel = (lo..=hi).collect(); }
            (_, true, _) => {
                if let Some(p) = t.sel.iter().position(|&x| x == row) { t.sel.remove(p); }
                else { t.sel.push(row); t.sel.sort_unstable(); }
                t.anchor = Some(row);
            }
            _ => { t.sel = vec![row]; t.anchor = Some(row); }
        }
    });
}

unsafe fn tile_click(hwnd: HWND, msg: u32, keys: usize, x: i32, y: i32) {
    let mut rc = RECT::default();
    let _ = GetClientRect(hwnd, &mut rc);
    let (scroll, n) = TILES.with(|t| { let t = t.borrow(); (t.scroll, t.items.len()) });
    let hit = tile_hit(rc.right - rc.left, x, y, scroll, n);
    // the heart band only counts on rows that have a heart
    let hit = hit.map(|(i, z)| (i, if z == 1 && !TILES.with(|t| t.borrow().items.get(i).is_some_and(|x| x.heart)) { 0 } else { z }));
    let shift = keys & 0x0004 != 0; // MK_SHIFT
    let ctrl = keys & 0x0008 != 0;  // MK_CONTROL
    match (msg, hit) {
        (WM_LBUTTONDOWN, Some((i, 1))) => { TILES.with(|t| t.borrow_mut().event_row = i); tile_notify(TN_STAR); }
        (WM_LBUTTONDOWN, Some((i, 2))) => {
            select_click(i, false, false);
            TILES.with(|t| t.borrow_mut().event_row = i);
            repaint_hwnd(hwnd);
            tile_notify(TN_MORE);
        }
        (WM_LBUTTONDOWN, Some((i, _))) => {
            select_click(i, shift, ctrl);
            TILES.with(|t| t.borrow_mut().event_row = i);
            repaint_hwnd(hwnd);
            tile_notify(TN_CHANGED);
        }
        (WM_LBUTTONDOWN, None) => {
            TILES.with(|t| { let mut t = t.borrow_mut(); t.sel.clear(); t.anchor = None; });
            repaint_hwnd(hwnd);
            tile_notify(TN_CHANGED);
        }
        (WM_LBUTTONDBLCLK, Some((i, 0))) => {
            select_click(i, false, false);
            TILES.with(|t| t.borrow_mut().event_row = i);
            repaint_hwnd(hwnd);
            tile_notify(TN_ACTIVATE);
        }
        (WM_RBUTTONUP, Some((i, _))) => {
            let on = TILES.with(|t| t.borrow().sel.contains(&i));
            if !on { select_click(i, false, false); }
            TILES.with(|t| t.borrow_mut().event_row = i);
            repaint_hwnd(hwnd);
            tile_notify(TN_MENU);
        }
        _ => {}
    }
}

unsafe extern "system" fn tile_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => { paint_tiles(hwnd); LRESULT(0) }
        WM_ERASEBKGND => LRESULT(1),
        WM_SIZE => { let s = TILES.with(|t| t.borrow().scroll); set_tile_scroll(hwnd, s); LRESULT(0) }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONUP => {
            let _ = SetFocus(Some(hwnd));
            let x = (lp.0 & 0xffff) as i16 as i32;
            let y = ((lp.0 >> 16) & 0xffff) as i16 as i32;
            tile_click(hwnd, msg, wp.0, x, y);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wp.0 >> 16) & 0xffff) as i16 as i32;
            let cur = TILES.with(|t| t.borrow().scroll);
            set_tile_scroll(hwnd, cur - delta * sc(40) / 120);
            LRESULT(0)
        }
        WM_VSCROLL => {
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let hgt = rc.bottom - rc.top;
            let cur = TILES.with(|t| t.borrow().scroll);
            let new = match (wp.0 & 0xffff) as u16 {
                0 => cur - sc(40),                       // SB_LINEUP
                1 => cur + sc(40),                       // SB_LINEDOWN
                2 => cur - hgt,                          // SB_PAGEUP
                3 => cur + hgt,                          // SB_PAGEDOWN
                4 | 5 => ((wp.0 >> 16) & 0xffff) as i32, // SB_THUMBPOSITION / SB_THUMBTRACK
                6 => 0,                                  // SB_TOP
                7 => i32::MAX,                           // SB_BOTTOM
                _ => cur,
            };
            set_tile_scroll(hwnd, new);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

// the sidebar, toolbar, tile grid and the buttons under it
unsafe fn create_list_controls(h: HWND) {
    let hi = GetModuleHandleW(None).unwrap();
    let tc = WNDCLASSW {
        style: CS_DBLCLKS, // needed for double-click to connect
        lpfnWndProc: Some(tile_proc), hInstance: hi.into(), lpszClassName: w!("RmTiles"),
        hbrBackground: GetSysColorBrush(COLOR_WINDOW), ..Default::default()
    };
    RegisterClassW(&tc);
    let t = WS_TABSTOP.0;
    // sidebar
    mk(h, "BUTTON", "Favorites", t, 8, 114, 140, 26, ID_VIEW_FAV);
    mk(h, "BUTTON", "Devices", t, 8, 146, 140, 26, ID_VIEW_DEV);
    mk(h, "BUTTON", "Credentials", t, 8, 178, 140, 26, ID_VIEW_CRED);
    mk(h, "BUTTON", "Gateways", t, 8, 210, 140, 26, ID_VIEW_GW);
    // heading and toolbar; "+" opens the connection form
    mk(h, "STATIC", "Saved Devices", 0, 166, 34, 400, 18, ID_HEAD);
    mk(h, "EDIT", "", t, 166, 57, 204, 22, ID_SEARCH);
    let c = mk(h, "COMBOBOX", "", 3 | WS_VSCROLL.0 | t, 380, 56, 190, 120, ID_SORT);
    let sel = ST.with(|s| match s.borrow().sort_by { SortBy::Name => 0, SortBy::Time => 1 });
    combo_fill(c, &["Device name", "Last connected"], sel);
    // the tile grid
    mk(h, "RmTiles", "", WS_VSCROLL.0, 166, 90, 404, 316, ID_LIST);
    // function buttons along the bottom row (where Connect used to be), for one device or a saved item
    mk(h, "BUTTON", "Add", t, 166, 620, 90, 26, ID_DEV_FAV);
    mk(h, "BUTTON", "Edit", t, 262, 620, 90, 26, ID_DEV_EDIT);
    mk(h, "BUTTON", "Delete", t, 358, 620, 90, 26, ID_DEV_DEL);
    // batch bar, for two or more selected; same bottom row
    mk(h, "STATIC", "", 0, 166, 422, 224, 18, ID_BATCH_LBL);
    mk(h, "BUTTON", "Connect", t, 166, 620, 90, 26, ID_BATCH_CONN);
    mk(h, "BUTTON", "Delete", t, 262, 620, 90, 26, ID_BATCH_DEL);
    mk(h, "BUTTON", "Clear selection", t, 358, 620, 110, 26, ID_BATCH_CLEAR);
    for id in LIST_UI.into_iter().chain(SINGLE_IDS).chain(BATCH_IDS) { let _ = ShowWindow(ctl(h, id), SW_HIDE); }
    layout_main(h);
}

// the main window: resizable and maximisable, with the first size as its minimum
fn main_style() -> WINDOW_STYLE {
    WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_THICKFRAME
}

// outer size of the first window (the smallest it may be dragged to)
unsafe fn main_min_size() -> (i32, i32) {
    let mut rc = RECT { left: 0, top: 0, right: sc(580), bottom: sc(676) };
    let _ = AdjustWindowRect(&mut rc, main_style(), false);
    (rc.right - rc.left, rc.bottom - rc.top)
}

// the lists stretch with the window: the tile grid grows, while the buttons, status and link stay at the bottom
unsafe fn layout_main(h: HWND) {
    let mut rc = RECT::default();
    let _ = GetClientRect(h, &mut rc);
    let (cw, ch) = (rc.right - rc.left, rc.bottom - rc.top);
    let place = |id: isize, x: i32, y: i32, w: i32, hh: i32| { let _ = MoveWindow(ctl(h, id), x, y, w, hh, true); };
    // heading, search and sort follow the top edge and the right edge
    place(ID_HEAD, sc(166), sc(34), cw - sc(176), sc(18));
    place(ID_SEARCH, sc(166), sc(57), sc(204), sc(22));
    place(ID_SORT, cw - sc(200), sc(56), sc(190), sc(120));
    // the tile grid fills the space down to the button row
    place(ID_LIST, sc(166), sc(90), cw - sc(176), ch - sc(154));
    // one row of function buttons, with the batch label just above it
    let row = ch - sc(56);
    place(ID_BATCH_LBL, sc(166), ch - sc(88), sc(224), sc(18));
    for (id, x, w) in [(ID_DEV_FAV, 166, 90), (ID_DEV_EDIT, 262, 90), (ID_DEV_DEL, 358, 90),
        (ID_BATCH_CONN, 166, 90), (ID_BATCH_DEL, 262, 90), (ID_BATCH_CLEAR, 358, 110)] {
        place(id, sc(x), row, sc(w), sc(26));
    }
    place(ID_STATUS, sc(166), ch - sc(24), sc(224), sc(18));
    place(ID_LINK, cw - sc(184), ch - sc(24), sc(164), sc(18));
}

// switch between the form (0) and the lists (1 favorites, 2 devices, 3 credentials, 4 gateways)
unsafe fn set_view(h: HWND, v: u8) {
    ST.with(|s| s.borrow_mut().view = v);
    let list_mode = v != 0;
    for id in [ID_TAB] { let _ = ShowWindow(ctl(h, id), if list_mode { SW_HIDE } else { SW_SHOW }); }
    if list_mode {
        let panels = ST.with(|s| s.borrow().panels.clone());
        for p in panels { let _ = ShowWindow(p, SW_HIDE); }
    } else {
        let n = SendMessageW(ctl(h, ID_TAB), TCM_GETCURSEL, None, None).0;
        show_page(h, n.max(0) as usize);
    }
    for id in LIST_UI { let _ = ShowWindow(ctl(h, id), if list_mode { SW_SHOW } else { SW_HIDE }); }
    // the open view's sidebar button is greyed out so it looks selected
    for (id, which) in [(ID_VIEW_FAV, 1u8), (ID_VIEW_DEV, 2), (ID_VIEW_CRED, 3), (ID_VIEW_GW, 4)] {
        let _ = EnableWindow(ctl(h, id), which != v);
    }
    if v != 0 { EDIT_IDX.with(|e| e.set(None)); }
    form_buttons(h);
    // Connect button is for the connection form only; the device lists connect by double-click, Enter or the menu
    let _ = ShowWindow(ctl(h, ID_CONNECT), if v == 0 { SW_SHOW } else { SW_HIDE });
    refresh_list(h);
}

// fill the tile grid for the current view, applying the search box
unsafe fn refresh_list(h: HWND) {
    let view = cur_view();
    let q = text(h, ID_SEARCH).trim().to_lowercase();
    let heading = match view { 1 => "Favorites", 3 => "Saved Credentials", 4 => "Saved Gateways", _ => "Saved Devices" };
    set_text(h, ID_HEAD, heading);
    let (shown, items): (Vec<usize>, Vec<Tile>) = ST.with(|s| {
        let s = s.borrow();
        let all: Vec<(usize, Tile)> = match view {
            3 => s.creds.iter().enumerate().map(|(i, c)| (i, Tile {
                title: c.name.clone(),
                sub: format!("{}  \u{00B7}  {}", if c.user.is_empty() { "No user".to_string() } else { c.user.clone() }, modified_text(c.mtime)),
                fav: false, heart: false, rgb: tile_color(&c.name) })).collect(),
            4 => s.gws.iter().enumerate().map(|(i, g)| (i, Tile {
                title: g.name.clone(), sub: format!("{}  \u{00B7}  {}", g.host, modified_text(g.mtime)), fav: false, heart: false, rgb: tile_color(&g.name) })).collect(),
            _ => shown_devices(&s, view).into_iter().map(|i| {
                let d = &s.devices[i];
                (i, Tile {
                    title: device_title(d),
                    sub: device_sub(&s, d),
                    fav: d.fav, heart: true, rgb: tile_color(&d.name) })
            }).collect(),
        };
        all.into_iter()
            .filter(|(_, t)| q.is_empty() || t.title.to_lowercase().contains(&q) || t.sub.to_lowercase().contains(&q))
            .unzip()
    });
    ST.with(|s| s.borrow_mut().shown = shown);
    TILES.with(|t| {
        let mut t = t.borrow_mut();
        t.items = items;
        t.list = true;
        let n = t.items.len();
        t.sel.retain(|&r| r < n);
        if t.anchor.is_some_and(|a| a >= n) { t.anchor = None; }
    });
    let tiles = ctl(h, ID_LIST);
    let scroll = TILES.with(|t| t.borrow().scroll);
    set_tile_scroll(tiles, scroll);
    refresh_form_combos(h);
    update_selection_ui(h);
}

// rows the user has selected in the tile grid
unsafe fn selected_rows(_h: HWND) -> Vec<usize> {
    TILES.with(|t| t.borrow().sel.clone())
}

// one selection: the single-device buttons; two or more: the batch bar with the count
unsafe fn update_selection_ui(h: HWND) {
    let view = cur_view();
    let list_mode = view != 0;
    let devices = view == 1 || view == 2;
    let saved = view >= 3;
    let n = if list_mode { selected_rows(h).len() } else { 0 };
    let dev_single = devices && n < 2;
    let multi = devices && n >= 2;
    let show = |id: isize, on: bool| { let _ = ShowWindow(ctl(h, id), if on { SW_SHOW } else { SW_HIDE }); };
    // New / Add is always there in the device and saved lists (not while several are selected)
    show(ID_DEV_FAV, (devices && !multi) || saved);
    show(ID_DEV_EDIT, dev_single || saved);
    show(ID_DEV_DEL, dev_single || saved);
    for id in BATCH_IDS { show(id, multi); }
    show(ID_SORT, devices);
    if multi {
        set_text(h, ID_BATCH_LBL, &format!("{n} selected"));
        set_text(h, ID_BATCH_CONN, &format!("Connect {n}"));
        set_text(h, ID_BATCH_DEL, &format!("Delete {n}"));
    }
}

// every tile deselected
unsafe fn clear_selection(h: HWND) {
    TILES.with(|t| { let mut t = t.borrow_mut(); t.sel.clear(); t.anchor = None; });
    repaint_hwnd(ctl(h, ID_LIST));
    update_selection_ui(h);
}

// messages from the tile grid
unsafe fn tile_event(h: HWND, code: u32) {
    let row = TILES.with(|t| t.borrow().event_row);
    match code {
        TN_ACTIVATE => enter_pressed(h),
        TN_CHANGED => update_selection_ui(h),
        TN_MENU | TN_MORE => show_tile_menu(h),
        TN_STAR => { if matches!(cur_view(), 1 | 2) { fav_row(h, row); } }
        _ => {}
    }
}

// star on a device tile
unsafe fn fav_row(h: HWND, row: usize) {
    let Some(i) = ST.with(|s| s.borrow().shown.get(row).copied()) else { return };
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let f = s.devices[i].fav;
        s.devices[i].fav = !f;
    });
    cfg_save();
    refresh_list(h);
}

// the right-click menu; it acts on the selection, with the same names as the buttons
unsafe fn show_tile_menu(h: HWND) {
    let saved = cur_view() >= 3;
    let Ok(menu) = CreatePopupMenu() else { return };
    let n = selected_rows(h).len();
    if !saved && n >= 2 {
        // several devices selected: the same actions as the batch bar
        let _ = AppendMenuW(menu, MF_STRING, ID_M_BCONN as usize, &HSTRING::from(format!("Connect {n}")));
        let _ = AppendMenuW(menu, MF_STRING, ID_M_BDEL as usize, &HSTRING::from(format!("Delete {n}")));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, ID_M_BCLR as usize, w!("Clear selection"));
    } else if saved {
        let _ = AppendMenuW(menu, MF_STRING, ID_M_EDIT as usize, w!("Edit"));
        let _ = AppendMenuW(menu, MF_STRING, ID_M_DEL as usize, w!("Delete"));
    } else {
        let _ = AppendMenuW(menu, MF_STRING, ID_M_CONN as usize, w!("Connect"));
        let _ = AppendMenuW(menu, MF_STRING, ID_M_CFG as usize, w!("Edit"));
        let _ = AppendMenuW(menu, MF_STRING, ID_M_FAV as usize, w!("Favorite"));
        let _ = AppendMenuW(menu, MF_STRING, ID_M_DUP as usize, w!("Duplicate"));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, ID_M_DEL as usize, w!("Delete"));
    }
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(h);
    let _ = TrackPopupMenu(menu, TPM_RIGHTBUTTON, pt.x, pt.y, Some(0), h, None);
    let _ = DestroyMenu(menu);
}

// copy of the selected device, with "(copy)" added to its name
// duplicate: the copy keeps the computer name; "(copy)" goes into its friendly name
// (the friendly name is taken from the computer name when the original has none)
unsafe fn dup_device(h: HWND) {
    let Some(i) = selected_device(h) else { set_status(h, "Select a device first"); return };
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let mut d = s.devices[i].clone();
        let base = if d.friendly.trim().is_empty() { d.name.clone() } else { d.friendly.clone() };
        d.friendly = clean_field(&format!("{base} (copy)"));
        d.fav = false;
        d.last = 0;
        s.devices.push(d);
        s.devices.len() - 1
    });
    cfg_save();
    refresh_list(h);
    set_status(h, "Device duplicated");
}


// ---- the Credentials and Gateway choices on the form (they replace the User name and Password fields) ----
// the saved credential chosen on the form; None = "Ask when required"
unsafe fn form_cred(h: HWND) -> Option<SavedCred> {
    let id = FORM_CRED.with(|c| c.get());
    if id == CRED_INLINE {
        // user name and password typed on the form
        return Some(SavedCred { id: 0, name: String::new(), user: text(h, ID_UPWD_USER).trim().to_string(), pass: text(h, ID_UPWD_PASS), mtime: 0 });
    }
    if id == 0 { return None; }
    ST.with(|s| s.borrow().creds.iter().find(|c| c.id == id).cloned())
}
// the saved credential with this user name (0 when none)
fn cred_id_for_user(user: &str) -> u64 {
    if user.is_empty() { return 0; }
    ST.with(|s| s.borrow().creds.iter().find(|c| c.user.eq_ignore_ascii_case(user)).map_or(0, |c| c.id))
}
// the saved gateway with this server name (0 when none)
fn gw_id_for_host(host: &str) -> u64 {
    if host.is_empty() { return 0; }
    ST.with(|s| s.borrow().gws.iter().find(|g| g.host.eq_ignore_ascii_case(host)).map_or(0, |g| g.id))
}
// fills both choice lists from the saved lists, keeping the choice when it still exists
// fills both choice lists from the saved lists, keeping the choice when it still exists
unsafe fn refresh_form_combos(h: HWND) {
    let (creds, gws) = ST.with(|s| { let s = s.borrow(); (s.creds.clone(), s.gws.clone()) });
    let cid = FORM_CRED.with(|c| c.get());
    let gid = FORM_GW.with(|c| c.get());
    let cid = if cid == CRED_INLINE || creds.iter().any(|c| c.id == cid) { cid } else { 0 };
    let gid = if gid == GW_INLINE || gws.iter().any(|g| g.id == gid) { gid } else { 0 };
    FORM_CRED.with(|c| c.set(cid));
    FORM_GW.with(|c| c.set(gid));

    // Ask when required, user name and password, then the saved credentials, then Add new
    let mut citems = vec!["Ask when required".to_string(), "User name and password".to_string()];
    citems.extend(creds.iter().map(|c| c.name.clone()));
    citems.push("Add new credential...".to_string());
    let crefs: Vec<&str> = citems.iter().map(|s| s.as_str()).collect();
    let cs = if cid == CRED_INLINE { 1 } else { creds.iter().position(|c| c.id == cid).map_or(0, |p| p + 2) };
    SendMessageW(ctl(h, ID_USER), CB_RESETCONTENT, None, None);
    combo_fill(ctl(h, ID_USER), &crefs, cs);

    // None, then the gateway typed on the form, then the saved gateways, then Add new
    let mut gitems = vec!["None".to_string(), "Use these gateway config".to_string()];
    gitems.extend(gws.iter().map(|g| g.name.clone()));
    gitems.push("Add new gateway...".to_string());
    let grefs: Vec<&str> = gitems.iter().map(|s| s.as_str()).collect();
    let gs = if gid == GW_INLINE { 1 } else { gws.iter().position(|g| g.id == gid).map_or(0, |p| p + 2) };
    SendMessageW(ctl(h, ID_GWSEL), CB_RESETCONTENT, None, None);
    combo_fill(ctl(h, ID_GWSEL), &grefs, gs);
    sync_gw(h);
    general_layout(h);
}
// the gateway chosen on the form becomes the gateway for the next connection
// the gateway chosen on the form becomes the gateway for the next connection
unsafe fn sync_gw(h: HWND) {
    let gid = FORM_GW.with(|c| c.get());
    if gid == GW_INLINE {
        // the gateway typed on the form
        let host = text(h, ID_GWSRV).trim().to_string();
        let logon = csel(h, ID_GWLOGON).clamp(0, 5);
        let token = if logon == 3 { text(h, ID_GWTOK).trim().to_string() } else { String::new() };
        let login = match logon {
            4 => { let (u, p) = form_cred(h).map(|c| (c.user, c.pass)).unwrap_or_default(); (host.clone(), u, p) }
            5 => (host.clone(), text(h, ID_GWUSER).trim().to_string(), text(h, ID_GWPASS)),
            _ => Default::default(),
        };
        GW_CRED.with(|c| *c.borrow_mut() = login);
        ST.with(|s| {
            let mut s = s.borrow_mut();
            let share = s.gw.share;
            s.gw = GwCfg { mode: 1, host, logon, bypass: false, token, share };
        });
        return;
    }
    let found = ST.with(|s| s.borrow().gws.iter().find(|g| gid != 0 && g.id == gid).cloned());
    // the login the gateway uses: the chosen credential, or the gateway's own user name and password
    let login = match &found {
        Some(g) if g.logon == 4 => ST.with(|s| s.borrow().creds.iter().find(|c| c.id == g.cred)
            .map(|c| (g.host.clone(), c.user.clone(), c.pass.clone())).unwrap_or_default()),
        Some(g) if g.logon == 5 => (g.host.clone(), g.user.clone(), g.pass.clone()),
        _ => (String::new(), String::new(), String::new()),
    };
    GW_CRED.with(|c| *c.borrow_mut() = login);
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let share = s.gw.share;
        s.gw = match &found {
            Some(g) => GwCfg { mode: 1, host: g.host.clone(), logon: g.logon, bypass: g.bypass, token: g.token.clone(), share },
            None => GwCfg { mode: 2, host: String::new(), logon: 0, bypass: false, token: String::new(), share },
        };
    });
}
unsafe fn combo_cred_changed(h: HWND) {
    let i = csel(h, ID_USER);
    let n = ST.with(|s| s.borrow().creds.len()) as i32;
    if i == n + 2 {
        // "Add new credential...": a new saved credential, selected when saved; otherwise the old choice stays
        let before = FORM_CRED.with(|c| c.get());
        match cred_form(h, None) {
            Some(c) => {
                let id = ST.with(|s| { let mut s = s.borrow_mut(); let id = next_id(&s); s.creds.push(SavedCred { id, ..c }); id });
                cfg_save();
                FORM_CRED.with(|x| x.set(id));
            }
            None => FORM_CRED.with(|x| x.set(before)),
        }
        refresh_list(h);
        return;
    }
    let id = match i {
        0 => 0,
        1 => CRED_INLINE,
        _ => ST.with(|s| s.borrow().creds.get(i as usize - 2).map_or(0, |c| c.id)),
    };
    FORM_CRED.with(|c| c.set(id));
    general_layout(h);
}
unsafe fn combo_gw_changed(h: HWND) {
    let i = csel(h, ID_GWSEL);
    let n = ST.with(|s| s.borrow().gws.len()) as i32;
    if i == n + 2 {
        // "Add new gateway...": a new saved gateway, selected when saved; otherwise the old choice stays
        let before = FORM_GW.with(|c| c.get());
        match gw_form(h, None) {
            Some(g) => {
                let id = ST.with(|s| { let mut s = s.borrow_mut(); let id = next_id(&s); s.gws.push(SavedGw { id, ..g }); id });
                cfg_save();
                FORM_GW.with(|x| x.set(id));
            }
            None => FORM_GW.with(|x| x.set(before)),
        }
        refresh_list(h);
        return;
    }
    let id = match i {
        0 => 0,
        1 => GW_INLINE,
        _ => ST.with(|s| s.borrow().gws.get(i as usize - 2).map_or(0, |g| g.id)),
    };
    FORM_GW.with(|c| c.set(id));
    sync_gw(h);
    general_layout(h);
}


// the Save button: stores the connection as a device (the one being edited, or a new one)
unsafe fn save_connection(h: HWND) {
    let server = text(h, ID_SERVER).trim().to_string();
    if server.is_empty() { set_status(h, "Enter computer name"); return; }
    sync_gw(h);
    let gw = ST.with(|s| s.borrow().gw.clone());
    let user = form_cred(h).map(|c| c.user).unwrap_or_default();
    remember(h, &server, &user, if gw.mode == 1 { gw.host.trim() } else { "" }, true);
    // back to the list the form came from
    EDIT_IDX.with(|e| e.set(None));
    set_view(h, EDIT_BACK.with(|e| e.get()));
    set_status(h, "Device saved");
}

// Edit on a device: opens the connection form with all of the device's settings
unsafe fn device_edit(h: HWND) {
    let Some(i) = selected_device(h) else { set_status(h, "Select a device first"); return };
    edit_index(h, i);
}
// open device i on the General tab for editing
unsafe fn edit_index(h: HWND, i: usize) {
    let d = ST.with(|s| s.borrow().devices[i].clone());
    let back = cur_view();
    let _ = SendMessageW(ctl(h, ID_TAB), TCM_SETCURSEL, Some(WPARAM(0)), None);
    set_view(h, 0);
    EDIT_BACK.with(|e| e.set(if back == 1 { 1 } else { 2 }));
    EDIT_IDX.with(|e| e.set(Some(i)));
    form_buttons(h);
    apply_device(h, &d);
    set_check(h, ID_SAVECONN, false);
    set_status(h, &format!("Editing {}", d.name));
}


// "Modified 5 min ago" for entries saved by this version; older entries have no time
fn modified_text(t: u64) -> String {
    if t == 0 { "Modified unknown".into() } else { format!("Modified {}", ago(t)) }
}

// the gateway a device uses: the saved gateway's name, else its server name, else none
fn gateway_label(s: &State, d: &Device) -> String {
    if let Some(g) = s.gws.iter().find(|g| d.gwid != 0 && g.id == d.gwid) { return g.name.clone(); }
    if !d.gw.is_empty() { return d.gw.clone(); }
    "none".into()
}

// Save and Cancel show on the connection form
unsafe fn form_buttons(h: HWND) {
    let form = cur_view() == 0;
    let _ = ShowWindow(ctl(h, ID_SAVEBTN), if form { SW_SHOW } else { SW_HIDE });
    let _ = ShowWindow(ctl(h, ID_CANCELBTN), if form { SW_SHOW } else { SW_HIDE });
}

// New: an empty connection form on the General tab, focus on the server name
unsafe fn new_connection(h: HWND) {
    let back = cur_view();
    EDIT_BACK.with(|e| e.set(if back == 1 { 1 } else { 2 }));
    EDIT_IDX.with(|e| e.set(None));
    let _ = SendMessageW(ctl(h, ID_TAB), TCM_SETCURSEL, Some(WPARAM(0)), None);
    set_view(h, 0);
    clear_form(h);
    let _ = SetFocus(Some(ctl(h, ID_SERVER)));
}

// empties the device fields: server, credential, gateway and the save checkbox
unsafe fn clear_form(h: HWND) {
    FORM_CRED.with(|c| c.set(0));
    FORM_GW.with(|c| c.set(0));
    GW_CRED.with(|c| *c.borrow_mut() = Default::default());
    set_text(h, ID_SERVER, "");
    set_text(h, ID_FRIENDLY, "");
    inline_fill(h, &Device::default());
    set_check(h, ID_SAVECONN, false);
    let defaults = DEFAULT_UI.with(|d| d.borrow().clone());
    if !defaults.is_empty() { ui_apply(h, &defaults); }
    refresh_form_combos(h);
    form_buttons(h);
}

// Esc or Cancel while editing a device: back to the device list, nothing saved
unsafe fn edit_cancel(h: HWND) {
    EDIT_IDX.with(|e| e.set(None));
    set_view(h, EDIT_BACK.with(|e| e.get()));
    set_status(h, "Cancelled");
}


// a device's row title: the friendly name, or the computer name when there is none
fn device_title(d: &Device) -> String {
    if d.friendly.is_empty() { d.name.clone() } else { d.friendly.clone() }
}
// a device's row subtitle: user and gateway, with the computer name first when a friendly name is set
fn device_sub(s: &State, d: &Device) -> String {
    let user = if d.user.is_empty() { "No credentials".to_string() } else { d.user.clone() };
    let gw = format!("Gateway: {}", gateway_label(s, d));
    if d.friendly.is_empty() { format!("{user}  \u{00B7}  {gw}") } else { format!("{}  \u{00B7}  {user}  \u{00B7}  {gw}", d.name) }
}



// lays out the General tab for the current choices: the user name and password rows when the
// credential is typed in, and the gateway rows when the gateway is typed in
unsafe fn general_layout(h: HWND) {
    let userpass = FORM_CRED.with(|c| c.get()) == CRED_INLINE;
    let inline_gw = FORM_GW.with(|c| c.get()) == GW_INLINE;
    let logon = csel(h, ID_GWLOGON).clamp(0, 5);
    // a row is greyed out (label and field) when the current choices do not use it
    let on = |id: isize, yes: bool| { let _ = EnableWindow(ctl(h, id), yes); };
    for id in [ID_L_UUSER, ID_UPWD_USER, ID_L_UPWD, ID_UPWD_PASS] { on(id, userpass); }
    for id in [ID_L_GWSRV, ID_GWSRV, ID_L_GWLOGON, ID_GWLOGON] { on(id, inline_gw); }
    for id in [ID_L_GWTOK, ID_GWTOK] { on(id, inline_gw && logon == 3); }
    for id in [ID_L_GWUSER, ID_GWUSER, ID_L_GWPASS, ID_GWPASS] { on(id, inline_gw && logon == 5); }
}


// the typed-in credential as one device field: user,encrypted password (no commas in the user name)
unsafe fn inline_cred_string(h: HWND) -> String {
    let user = clean_field(&text(h, ID_UPWD_USER).trim().replace(',', ""));
    format!("{},{}", user, enc_secret(&text(h, ID_UPWD_PASS)))
}

// the typed-in gateway as one device field: logon,server,user,encrypted password,encrypted token
unsafe fn inline_gw_string(h: HWND) -> String {
    let host = clean_field(&text(h, ID_GWSRV).trim().replace(',', ""));
    let logon = csel(h, ID_GWLOGON).max(0);
    let user = clean_field(&text(h, ID_GWUSER).trim().replace(',', ""));
    let pass = enc_secret(&text(h, ID_GWPASS));
    let tok = enc_secret(&text(h, ID_GWTOK).trim());
    format!("{logon},{host},{user},{pass},{tok}")
}

// fills the typed-in credential and gateway fields from a device (empty when it has none)
unsafe fn inline_fill(h: HWND, d: &Device) {
    let (cu, cp) = match d.cri.split_once(',') {
        Some((u, p)) => (u.to_string(), dpapi_unhex(p).unwrap_or_default()),
        None => (String::new(), String::new()),
    };
    set_text(h, ID_UPWD_USER, &cu);
    set_text(h, ID_UPWD_PASS, &cp);
    let g: Vec<&str> = d.gwi.split(',').collect();
    let gf = |i: usize| g.get(i).copied().unwrap_or("");
    let logon: i32 = gf(0).parse().unwrap_or(0).clamp(0, 5);
    set_text(h, ID_GWSRV, gf(1));
    set_csel(h, ID_GWLOGON, logon);
    set_text(h, ID_GWUSER, gf(2));
    set_text(h, ID_GWPASS, &dpapi_unhex(gf(3)).unwrap_or_default());
    set_text(h, ID_GWTOK, &dpapi_unhex(gf(4)).unwrap_or_default());
}