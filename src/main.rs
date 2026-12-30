#![windows_subsystem = "windows"]
use std::cell::RefCell;
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DwmSetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWINDOWATTRIBUTE};
use windows::Win32::Security::Credentials::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Variant::*;
use windows::Win32::System::Threading::{AttachThreadInput, CreateMutexW, GetCurrentThreadId};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetFocus, GetKeyState, IsWindowEnabled, SetFocus, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_A, VK_CONTROL, VK_ESCAPE, VK_MENU};
use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::*;

const CLSIDS: [&str; 3] = [
    "{A0C63C30-F08D-4AB4-907C-34905D770C7D}", // v10
    "{7CACBD7B-0D99-468F-AC33-22E4E0A6C1D8}", // v9
    "{7584C670-2274-4EFB-B00B-D6AABA6D3850}", // v6+
];
const IID_NONSCRIPTABLE: u128 = 0x2F079C4C_87B2_4AFD_97AB_20CDB43038AE;

const WM_RDP_EVENT: u32 = WM_APP + 1;
const WM_SESS_CLOSE: u32 = WM_APP + 2;
const WM_UPDATE_AVAIL: u32 = WM_APP + 3;
const WM_UPDATE_READY: u32 = WM_APP + 4;
const WM_UPDATE_FAIL: u32 = WM_APP + 5;
const WM_ASK_FILE: u32 = WM_APP + 7; // a .rdp file was opened: ask before connecting
const WM_CONNECT_GO: u32 = WM_APP + 60; // wparam = session id; the computer answered, connect now
const WM_CONNECT_FAIL: u32 = WM_APP + 6; // wparam = session id; text is in CONN_ERR

// control ids
const ID_STATUS: isize = 301;
const ID_CONNECT: isize = 302;
const ID_LINK: isize = 305;
const GITHUB_URL: &str = "https://github.com/pirate585/rusty-mstsc";
const DEFAULT_UPDATE_SRC: &str = "pirate585/rusty-mstsc";
const ID_SUB: isize = 63; // the line under the heading (a count or a hint)
// the main window (smallest size, and the size of the first start) and the sidebar, in CSS pixels at 96 dpi
const MAIN_W: i32 = 760;
const MAIN_H: i32 = 600;
const FIRST_W: i32 = 1120;
const FIRST_H: i32 = 740;
const TOP_H: i32 = 44;     // top bar height
const SIDE_W: i32 = 220;   // sidebar width
const CONTENT_X: i32 = 244; // content column: sidebar plus a 24 gap
const ID_SERVER: isize = 1;
const ID_USER: isize = 2;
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
const ID_VIEW_SET: isize = 65;
const NAV: [isize; 6] = [ID_VIEW_CONNECT, ID_VIEW_FAV, ID_VIEW_DEV, ID_VIEW_CRED, ID_VIEW_GW, ID_VIEW_SET]; // in the order of the view numbers
const ID_THEME: isize = 114; // Light / Dark mode toggle button
const ID_BRAND: isize = 64;
const ID_SEARCH: isize = 61;
const ID_HEAD: isize = 62;
const ID_GWSEL: isize = 80;
const ID_SAVEAS: isize = 86;    // Quick Connect: keep it as a device
const ID_SAVEGO: isize = 87;    // drawer: Save & Connect
const ID_CLOSEX: isize = 88;
const ID_DTITLE: isize = 115;
const ID_DSTAT: isize = 116;    // drawer: what has to be corrected
const ID_SUMMARY: isize = 69;
const ID_THEMESEL: isize = 66;
const ID_LOGLAST: isize = 67;
const ID_LOGDIR: isize = 68;
const ID_TAB0: isize = 130;     // four settings tabs
const ID_DEPTH0: isize = 140;   // four colour depths
const ID_SAVEBTN: isize = 83;
const ID_CANCELBTN: isize = 84;
const ID_FRIENDLY: isize = 85;
const ID_UPWD_USER: isize = 96;
const ID_UPWD_PASS: isize = 98;
const ID_GWSRV: isize = 103;
const ID_GWLOGON: isize = 105;
const ID_GWTOK: isize = 107;
const ID_GWUSER: isize = 109;
const ID_GWPASS: isize = 111;
// inline gateway: the saved credential for logon method 4, and bypass for local addresses
const ID_GWCRED: isize = 121;
const ID_GWBYPASS: isize = 122;
const ID_ADMIN: isize = 123; // admin mode (mstsc /admin)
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
const LIST_UI: [isize; 3] = [ID_SEARCH, ID_SORT, ID_LIST]; // the heading and subtitle show in every view
const FORM_ID: isize = 500; // first control id of the form dialog; field i uses FORM_ID + i
const GW_LOGON: [&str; 6] = ["Allow me to select later", "Ask for password", "Smart card or Windows Hello for Business", "Gateway Access Token", "Use saved credential", "User name and password"];
// gateway logon 4 = the saved credential picked on the gateway; its password is sent like "Ask for password"
fn credsrc_idx(logon: i32) -> usize { if logon == 4 || logon == 5 { 1 } else { logon.clamp(0, 3) as usize } }
// the saved credential of the device's gateway, for logon 4: (gateway host, user, password)
thread_local! { static DEFAULT_UI: RefCell<String> = RefCell::new(String::new()); }
thread_local! { static GW_CRED: RefCell<(String, String, String)> = RefCell::new(Default::default()); }
// label ids in the form dialog (field i label = LBL_BASE + i)
const PAGE_QUICK: u8 = 0;
const PAGE_EDIT: u8 = 1;
const PAGE_ADD: u8 = 2;
const PAGE_SET: u8 = 3; // the defaults for new devices, on the Settings page
const LBL_BASE: isize = 520;
const FORM_TITLE: isize = 540;
const FORM_NOTE: isize = 541; // what is missing, in red
// the credential and gateway chosen on the form (0 = none / ask when required)
thread_local! {
    static FORM_CRED: std::cell::Cell<u64> = std::cell::Cell::new(0);
    static FORM_GW: std::cell::Cell<u64> = std::cell::Cell::new(0);
    // the saved credential picked for the inline gateway's logon method 4 (0 = none)
    static FORM_GWCRED: std::cell::Cell<u64> = std::cell::Cell::new(0);
    // the device being edited on the connection form (None = a new connection)
    static EDIT_IDX: std::cell::Cell<Option<usize>> = std::cell::Cell::new(None);
    // the list the device edit came from (1 favorites or 2 devices), so Cancel and Save go back there
    static EDIT_BACK: std::cell::Cell<u8> = std::cell::Cell::new(2);
    // what the connection form is open as: PAGE_QUICK, PAGE_EDIT or PAGE_ADD
    static FORM_PAGE: std::cell::Cell<u8> = const { std::cell::Cell::new(PAGE_QUICK) };
    // what was typed on Quick Connect before Edit or Add borrowed the form; put back when they close
    static QUICK_KEEP: RefCell<Option<Device>> = const { RefCell::new(None) };
}
// stage 3: the batch bar (two or more selected) and the single-device buttons (zero or one selected)
const ID_BATCH_LBL: isize = 50;
const ID_BATCH_CONN: isize = 51;
const ID_BATCH_DEL: isize = 52;
const ID_BATCH_CLEAR: isize = 53;
const BATCH_IDS: [isize; 4] = [ID_BATCH_LBL, ID_BATCH_CONN, ID_BATCH_DEL, ID_BATCH_CLEAR];
const IID_EXTENDED: u128 = 0x302D8188_0052_4807_806A_362B628F9AC5; // IMsRdpExtendedSettings
const IID_NONSCRIPTABLE5: u128 = 0x4F6996D5_D7B1_412C_B0FF_063718566907;
const TIMER_RESIZE: usize = 1;
const TIMER_CONNECT: usize = 2;
const TIMER_REVEAL: usize = 5; // shows a session window that has waited long enough
const REVEAL_MS: u32 = 5000;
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

// an error from the control: its code, and its own text when it gave one
struct ComErr { code: HRESULT, text: String }
impl From<windows::core::Error> for ComErr {
    fn from(e: windows::core::Error) -> Self { ComErr { code: e.code(), text: String::new() } }
}
type ComResult = std::result::Result<VARIANT, ComErr>;
// the error as one line: the text and the code
fn err_text(e: &ComErr) -> String {
    let t = if e.text.is_empty() { e.code.message() } else { e.text.clone() };
    format!("{} (0x{:08X})", t.split_whitespace().collect::<Vec<_>>().join(" "), e.code.0)
}
// ================= late-bound IDispatch helper =================
#[derive(Clone)]
struct Disp(IDispatch);
impl Disp {
    unsafe fn invoke(&self, name: &str, flags: DISPATCH_FLAGS, args: &mut [VARIANT]) -> ComResult {
        let _real = RealPixels::on(); // windows the control creates must match the session window they go in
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
        let mut ei = EXCEPINFO::default();
        let r = self.0.Invoke(id, &GUID::zeroed(), 0x0409, flags, &dp, Some(&mut res), Some(&mut ei), None);
        // "exception occurred" hides the control's own error: use that one
        let r = r.map_err(|e| {
            if e.code() != DISP_E_EXCEPTION { return ComErr::from(e); }
            if let Some(f) = ei.pfnDeferredFillIn { let _ = f(&mut ei); }
            let code = if ei.scode != 0 { HRESULT(ei.scode) } else { e.code() };
            ComErr { code, text: ei.bstrDescription.to_string() }
        });
        let _ = (std::mem::ManuallyDrop::into_inner(ei.bstrSource), std::mem::ManuallyDrop::into_inner(ei.bstrDescription), std::mem::ManuallyDrop::into_inner(ei.bstrHelpFile));
        for a in args.iter_mut() { let _ = VariantClear(a); }
        r?;
        Ok(res)
    }
    unsafe fn get_i32(&self, n: &str) -> i32 {
        self.invoke(n, DISPATCH_PROPERTYGET, &mut []).ok().and_then(|v| vget_i32(&v)).unwrap_or(0)
    }
    unsafe fn child(&self, n: &str) -> Option<Disp> {
        let v = self.invoke(n, DISPATCH_PROPERTYGET, &mut []).ok()?;
        vget_disp(&v).map(Disp)
    }
    // Windows' own explanation of a disconnect code (empty when it has none)
    unsafe fn error_text(&self, code: i32, ext: i32) -> String {
        let Ok(mut v) = self.invoke("GetErrorDescription", DISPATCH_METHOD, &mut [code.to_v(), ext.to_v()]) else { return String::new() };
        let a = &*v.Anonymous.Anonymous;
        let t = if a.vt == VT_BSTR { a.Anonymous.bstrVal.to_string() } else { String::new() };
        let _ = VariantClear(&mut v);
        t.split_whitespace().collect::<Vec<_>>().join(" ")
    }
    unsafe fn call(&self, n: &str) -> ComResult {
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
        if let Err(e) = self.invoke(n, DISPATCH_PROPERTYPUT, &mut [v.to_v()]) {
            log_line(&format!("setting {n} not accepted: {}", err_text(&e)));
            failed.push(n);
        }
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
    // Windows' text scaling for the session from its first picture on: IMsRdpExtendedSettings::put_Property (vtable slot 3).
    // The server ignores both values unless both are valid (100-500, and 100, 140 or 180)
    unsafe fn set_scale(&self, percent: i32) -> bool {
        let mut p: *mut c_void = std::ptr::null_mut();
        if self.0.query(&GUID::from_u128(IID_EXTENDED), &mut p).is_err() || p.is_null() { return false; }
        let unk = IUnknown::from_raw(p);
        let vt = *(p as *mut *const usize);
        let f: unsafe extern "system" fn(*mut c_void, *const u16, *const VARIANT) -> HRESULT = std::mem::transmute(*vt.add(3));
        let ok = [("DesktopScaleFactor", percent as u32), ("DeviceScaleFactor", 100)].into_iter().all(|(n, v)| {
            let (n, v) = (BSTR::from(n), VARIANT::from(v)); // must be an unsigned 32-bit value
            f(p, n.as_ptr(), &v).is_ok()
        });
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
// The control asks the sink for this exact interface when it subscribes, and refuses one that only knows IDispatch.
// A dispinterface has no methods of its own: every event arrives through IDispatch::Invoke.
#[interface("336D5562-EFA8-482E-8CB3-C5C0FC7A7DB6")]
unsafe trait IMsTscAxEvents: IDispatch {}
#[implement(IMsTscAxEvents, IDispatch)]
struct Sink { hwnd: isize, sid: u32 }
impl IMsTscAxEvents_Impl for Sink_Impl {}
impl IDispatch_Impl for Sink_Impl {
    fn GetTypeInfoCount(&self) -> Result<u32> { Ok(0) }
    fn GetTypeInfo(&self, _: u32, _: u32) -> Result<ITypeInfo> { Err(E_NOTIMPL.into()) }
    fn GetIDsOfNames(&self, _: *const GUID, _: *const PCWSTR, _: u32, _: u32, _: *mut i32) -> Result<()> { Err(E_NOTIMPL.into()) }
    fn Invoke(&self, id: i32, _: *const GUID, _: u32, _: DISPATCH_FLAGS, p: *const DISPPARAMS,
              _: *mut VARIANT, _: *mut EXCEPINFO, _: *mut u32) -> Result<()> {
        unsafe {
            // 1 Connecting, 2 Connected, 3 LoginComplete, 4 Disconnected(reason), 10 FatalError, 11 Warning
            let mut arg = 0i32;
            // 15 ConfirmClose: the X on the full-screen connection bar. The answer is "not yet", and the main window asks
            // the same question as for the X of a session window
            if id == 15 {
                if p.is_null() || (*p).cArgs < 1 || (*p).rgvarg.is_null() { return Ok(()); }
                let v = &mut (*(*p).rgvarg).Anonymous.Anonymous;
                if v.vt.0 != VT_BYREF.0 | VT_BOOL.0 || v.Anonymous.pboolVal.is_null() { return Ok(()); }
                *v.Anonymous.pboolVal = VARIANT_BOOL(0);
            }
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

// Microsoft's extended disconnect reasons: why the server ended the session
fn ext_text(c: i32) -> String {
    let t = match c {
        0 => return String::new(),
        1 => "an administrator or program disconnected the session",
        2 => "an administrator or program logged the user off",
        3 => "idle time limit reached",
        4 => "logon time limit reached",
        5 => "another user connected to the session",
        6 => "server out of memory",
        7 => "server denied the connection",
        8 => "server denied the connection (FIPS)",
        9 => "user is not allowed to log on remotely",
        10 => "server requires the password to be typed again",
        11 => "the user disconnected the session",
        12 => "the user logged off",
        _ => "",
    };
    if t.is_empty() { format!("; extended code {c}") } else { format!("; {t} (extended code {c})") }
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
        // older versions put "(copy)" into the computer name when duplicating, which cannot connect: it is a friendly name
        let host = name.split(" (copy)").next().unwrap_or("").trim().to_string();
        let old_copy = host != name && !host.is_empty();
        let label = f.get(8).unwrap_or(&"").to_string();
        let friendly = if old_copy && label.is_empty() { name.clone() } else { label };
        let name = if old_copy { host } else { name };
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
            friendly,
            gwi: f.get(9).unwrap_or(&"").to_string(),
            cri: f.get(10).unwrap_or(&"").to_string(),
        })
    }
}
// '|' is the separator in config.txt, so it is removed from stored text
fn clean_field(s: &str) -> String { s.replace(['|', '\n', '\r'], "") }
// a value written into one .rdp line: line breaks would start a new (injected) setting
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
    gw: String,         // that gateway's name
    live: bool,         // has signed in
    dynres: bool,       // false with multimon
    dpi: i32,           // scaling of the monitor its window is on
    last: (i32, i32),   // size last sent to the server
    retries: u8,
    full: bool,         // starts in full screen
    multimon: bool,
    before_full: Option<(i32, WINDOWPLACEMENT)>, // window style and place to go back to; set while in full screen
}

// outer size in pixels, the scaling it was measured at, and whether the window was maximised
#[derive(Clone, Copy, PartialEq)]
struct WinSize { w: i32, h: i32, dpi: i32, max: bool }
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
    gw: GwCfg,
    update: String,
    defui: String,       // the same, as chosen on the Settings page for new devices
    ui: String,          // last-used Display / Local Resources / Experience / Advanced settings
	tried: String,       // version we last asked to install (stops update loops)
    no_persist: bool,    // settings came from a .rdp file or /f: don't overwrite last-used
    admin: bool,
    win: Option<WinSize>, // the main window's size when it was last open
    font: HFONT, // the normal text font of all controls
}
thread_local! {
    static ST: RefCell<State> = RefCell::new(State {
        main: HWND::default(), panels: vec![], sessions: vec![], next_id: 1,
        hist: vec![], devices: vec![], sort_by: SortBy::Name, sort_desc: false, view: 0, shown: vec![], creds: vec![], gws: vec![], gw: GwCfg::default(), update: String::new(),
        ui: String::new(), defui: String::new(), no_persist: false, admin: false, win: None, tried: String::new(),
        font: HFONT::default() });
}

// ================= DPI / system paths =================
static DPI: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(96);
fn dpi() -> i32 { DPI.load(std::sync::atomic::Ordering::Relaxed) }
fn sc(v: i32) -> i32 { v * dpi() / 96 }

// Windows stretches the windows of this app on a monitor whose scaling differs from the main one, which blurs them.
// Session windows are made "per monitor aware" instead: they get the real pixels of the monitor they are on. A window
// takes this over from the thread that creates it, so it is switched on around the calls that need it and off again by
// drop. Sizes and positions are real pixels meanwhile. Before Windows 10 1607 this does nothing
struct RealPixels(*mut c_void);
type SetCtx = unsafe extern "system" fn(*mut c_void) -> *mut c_void;
type DpiOf = unsafe extern "system" fn(HWND) -> u32;
unsafe fn dpi_calls() -> Option<(SetCtx, DpiOf)> {
    static CALLS: std::sync::OnceLock<Option<(SetCtx, DpiOf)>> = std::sync::OnceLock::new();
    *CALLS.get_or_init(|| {
        let u = GetModuleHandleW(w!("user32.dll")).ok()?;
        Some((std::mem::transmute::<_, SetCtx>(GetProcAddress(u, s!("SetThreadDpiAwarenessContext"))?),
            std::mem::transmute::<_, DpiOf>(GetProcAddress(u, s!("GetDpiForWindow"))?)))
    })
}
impl RealPixels {
    // -4 is DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 (Windows 10 1703), -3 the first version of it (1607).
    // The call returns null when Windows does not know the value
    unsafe fn on() -> Self {
        let Some(c) = dpi_calls() else { return RealPixels(std::ptr::null_mut()) };
        let old = (c.0)(-4isize as *mut c_void);
        RealPixels(if old.is_null() { (c.0)(-3isize as *mut c_void) } else { old })
    }
}
impl Drop for RealPixels {
    fn drop(&mut self) { if !self.0.is_null() { unsafe { if let Some(c) = dpi_calls() { (c.0)(self.0); } } } }
}
// the scaling of the monitor a session window is on
unsafe fn window_dpi(win: HWND) -> i32 {
    match dpi_calls().map_or(0, |c| (c.1)(win)) { 0 => dpi(), d => d as i32 }
}

// full System32 path: no lookup in the app folder
fn sys_exe(name: &str) -> std::path::PathBuf {
    let mut b = [0u16; 260];
    let n = unsafe { GetSystemDirectoryW(Some(&mut b)) } as usize;
    let dir = if n == 0 || n >= b.len() { "C:\\Windows\\System32".into() } else { String::from_utf16_lossy(&b[..n]) };
    std::path::Path::new(&dir).join(name)
}

// ================= log file: one file per day in %APPDATA%\rusty-mstsc\logs, 7 days kept (times are UTC) =================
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
        let msg: String = msg.chars().map(|c| if c.is_control() { ' ' } else { c }).collect(); // one entry, one line
        let _ = writeln!(f, "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC  {msg}", t / 3600, t / 60 % 60, t % 60);
    }
}
// deletes log files not written for 7 days
fn prune_logs() {
    let Ok(rd) = std::fs::read_dir(log_dir()) else { return };
    let cutoff = std::time::SystemTime::now() - std::time::Duration::from_secs(7 * 86400);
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
                "hist" => if !g(0).contains(" (copy)") { st.hist.push(Hist { server: g(0), user: g(1), gw: g(2) }) },
                "update" => st.update = g(0).trim().to_string(),
                "ui" => st.ui = g(0).trim().to_string(),
                "defui" => st.defui = g(0).trim().to_string(),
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
                "win" => {
                    let n = |i: usize| g(i).trim().parse::<i32>().unwrap_or(0);
                    if n(0) > 0 && n(1) > 0 && n(2) > 0 { st.win = Some(WinSize { w: n(0), h: n(1), dpi: n(2), max: n(3) == 1 }); }
                }
                "theme" => DARK.with(|d| d.set(v == "dark")),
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
    o += &format!("theme={}\n", if DARK.with(|d| d.get()) { "dark" } else { "light" });
        if let Some(z) = &st.win { o += &format!("win={}|{}|{}|{}\n", z.w, z.h, z.dpi, z.max as i32); }
        for c in &st.creds { o += &format!("cred={}|{}|{}|{}|{}\n", c.id, clean_field(&c.name), clean_field(&c.user), enc_secret(&c.pass), c.mtime); }
        for g in &st.gws { o += &format!("savedgw={}|{}|{}|{}|{}|{}|{}|{}|{}|{}\n", g.id, clean_field(&g.name), clean_field(&g.host), g.logon, g.bypass as i32, enc_secret(&g.token), g.cred, clean_field(&g.user), enc_secret(&g.pass), g.mtime); }
        if !st.update.is_empty() { o += &format!("update={}\n", clean_field(&st.update)); }
        if !st.defui.is_empty() { o += &format!("defui={}\n", clean_field(&st.defui)); }
        if !st.ui.is_empty() { o += &format!("ui={}\n", clean_field(&st.ui)); }
        if !st.tried.is_empty() { o += &format!("tried={}\n", clean_field(&st.tried)); }
        // last RD Gateway settings; token is DPAPI-encrypted (current Windows user only)
        let g = &st.gw;
        let tok = if g.token.is_empty() { String::new() } else { unsafe { dpapi_hex(&g.token) }.unwrap_or_default() };
        o += &format!("gw={}|{}|{}|{}|{}|{}\n", g.mode, clean_field(&g.host), g.logon, g.bypass as i32, g.share as i32, tok);
        o
    });
    // nothing changed since the last save: nothing to write
    thread_local! { static LAST: RefCell<String> = const { RefCell::new(String::new()) }; }
    if LAST.with(|l| *l.borrow() == s) && !SAVE_FAILED.swap(false, std::sync::atomic::Ordering::Relaxed) { return; }
    LAST.with(|l| *l.borrow_mut() = s.clone());
    let _ = saver().send((Some(s), None));
}
static SAVE_FAILED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
type SaveJob = (Option<String>, Option<std::sync::mpsc::Sender<()>>); // text to write; who to tell when all is written
// the disk is written by a thread of its own, in order, so a slow disk or virus scanner does not freeze the window
fn saver() -> std::sync::mpsc::Sender<SaveJob> {
    static TX: std::sync::OnceLock<Mutex<std::sync::mpsc::Sender<SaveJob>>> = std::sync::OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<SaveJob>();
        std::thread::spawn(move || for (text, done) in rx {
            if let Some(t) = text { cfg_write(&t); }
            if let Some(d) = done { let _ = d.send(()); }
        });
        Mutex::new(tx)
    }).lock().unwrap().clone()
}
// waits until everything saved so far is on disk (before the app ends)
fn cfg_flush() {
    let (tx, rx) = std::sync::mpsc::channel();
    if saver().send((None, Some(tx))).is_ok() { let _ = rx.recv_timeout(std::time::Duration::from_secs(15)); }
}
fn cfg_write(s: &str) {
    let t0 = std::time::Instant::now();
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
    if let Err(e) = saved {
        SAVE_FAILED.store(true, std::sync::atomic::Ordering::Relaxed);
        log_line(&format!("could not save config.txt: {e}"));
    }
    let ms = t0.elapsed().as_millis();
    if ms > 500 { log_line(&format!("slow disk: writing config.txt took {ms} ms")); }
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
    let mut b = vec![0u16; 32768]; // as much as an edit box takes: gateway tokens can be long
    let n = GetWindowTextW(ctl(h, id), &mut b);
    String::from_utf16_lossy(&b[..n as usize])
}
unsafe fn set_text(h: HWND, id: isize, s: &str) { let _ = SetWindowTextW(ctl(h, id), &HSTRING::from(s)); }
unsafe fn checked(h: HWND, id: isize) -> bool { SendMessageW(ctl(h, id), BM_GETCHECK, None, None).0 == 1 }
unsafe fn set_check(h: HWND, id: isize, on: bool) {
    SendMessageW(ctl(h, id), BM_SETCHECK, Some(WPARAM(on as usize)), None);
}
// the bottom line: what to correct, and what was saved or removed. Connection results are not shown there: failures
// have their own box, and everything goes to the log
unsafe fn set_status(h: HWND, s: &str) {
    // the drawer covers the bottom line, so it has a line of its own
    if drawer_open() { set_text(h, ID_DSTAT, s); } else { set_text(h, ID_STATUS, s); }
}
// a problem: on the status line and in the log
unsafe fn set_error(h: HWND, s: &str) { log_line(s); set_status(h, s); }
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
    SendMessageW(c, WM_SETFONT, Some(WPARAM(ST.with(|s| s.borrow().font).0 as usize)), Some(LPARAM(1)));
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
// ================= the connection form: Quick Connect, Settings, and the Edit / Add Device drawer =================
// There is one set of controls. `layout_form` places the ones a page needs and hides the others; labels, cards and
// the frames of text boxes are painted from the same layout. The host window holds them all: it is part of the main
// window for Quick Connect and Settings, and moves into the drawer window for Edit Device and Add Device.
const TAB_NAMES: [&str; 4] = ["Display", "Local Resources", "Experience", "Advanced"];
const TAB_ICONS: [&str; 4] = ["\u{E7F4}", "\u{E81E}", "\u{E9E9}", "\u{EA18}"];
const DEPTHS: [&str; 4] = ["15-bit", "16-bit", "24-bit", "32-bit"];
const DRAWER_W: i32 = 448;
const DRAWER_BAR: i32 = 64; // height of the drawer's top and bottom bars

#[derive(Clone, Copy, PartialEq)]
enum Ink { Text, Muted, Subtle, Accent }
#[derive(Clone, PartialEq)]
enum It {
    Card(RECT, bool),   // a rounded box; true: red tint
    Field(RECT, isize), // the frame of a text box
    Line(RECT),
    Text { x: i32, y: i32, right: bool, s: String, px: i32, weight: i32, face: &'static str, ink: Ink },
}
#[derive(Clone, PartialEq, Default)]
struct Lay { it: Vec<It>, put: Vec<(isize, RECT)>, scroll: i32 }
impl Lay {
    fn r(&self, x: i32, y: i32, w: i32, h: i32) -> RECT {
        let t = sc(y) - self.scroll;
        RECT { left: sc(x), top: t, right: sc(x + w), bottom: t + sc(h) }
    }
    fn txt(&mut self, x: i32, y: i32, s: &str, px: i32, weight: i32, ink: Ink) {
        self.it.push(It::Text { x: sc(x), y: sc(y) - self.scroll, right: false, s: s.into(), px, weight, face: "Segoe UI", ink });
    }
    fn txt_r(&mut self, x: i32, y: i32, s: &str, px: i32, ink: Ink) {
        self.it.push(It::Text { x: sc(x), y: sc(y) - self.scroll, right: true, s: s.into(), px, weight: 400, face: "Segoe UI", ink });
    }
    fn icon(&mut self, x: i32, y: i32, s: &str) {
        self.it.push(It::Text { x: sc(x), y: sc(y) - self.scroll, right: false, s: s.into(), px: 15, weight: 400, face: "Segoe MDL2 Assets", ink: Ink::Accent });
    }
    fn lab(&mut self, x: i32, y: i32, s: &str) { self.txt(x, y, s, 12, 400, Ink::Muted); }
    fn card(&mut self, x: i32, y: i32, w: i32, h: i32) { let r = self.r(x, y, w, h); self.it.push(It::Card(r, false)); }
    fn line(&mut self, x: i32, y: i32, w: i32) { let mut r = self.r(x, y, w, 1); r.bottom = r.top + 1; self.it.push(It::Line(r)); }
    fn put(&mut self, id: isize, x: i32, y: i32, w: i32, h: i32) { let r = self.r(x, y, w, h); self.put.push((id, r)); }
    // a text box: the frame is 32 high, the edit control sits inside it
    fn field(&mut self, id: isize, x: i32, y: i32, w: i32) {
        let r = self.r(x, y, w, 32);
        self.it.push(It::Field(r, id));
        self.put(id, x + 10, y + 7, w - 20, 18);
    }
    fn combo(&mut self, id: isize, x: i32, y: i32, w: i32) { self.put(id, x, y, w, 260); } // the height includes the open list
}

thread_local! {
    static LAYOUT: RefCell<Lay> = RefCell::new(Lay::default());
    static FORM_TAB: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static FORM_SCROLL: std::cell::Cell<i32> = const { std::cell::Cell::new(0) };
    // the form is lent out for connecting a saved device: what it holds is not the user's Quick Connect or Settings
    static LENT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static WINS: std::cell::Cell<(isize, isize, isize)> = const { std::cell::Cell::new((0, 0, 0)) }; // host, drawer, shade
}
fn host_win() -> HWND { HWND(WINS.with(|w| w.get()).0 as *mut c_void) }
fn drawer_win() -> HWND { HWND(WINS.with(|w| w.get()).1 as *mut c_void) }
fn shade_win() -> HWND { HWND(WINS.with(|w| w.get()).2 as *mut c_void) }
fn drawer_open() -> bool { matches!(FORM_PAGE.with(|f| f.get()), PAGE_EDIT | PAGE_ADD) }

const SWITCHES: [(isize, &str, &str); 11] = [
    (ID_MON, "Use all my monitors", "Spread the session over every display"),
    (ID_BAR, "Display the connection bar", "Show the top control bar when in full screen"),
    (ID_PRINT, "Printers", "Use this computer's printers"),
    (ID_CLIP, "Clipboard", "Copy and paste between the computers"),
    (ID_DRIVES, "Drives", "Share this computer's drives"),
    (ID_SMART, "Smart cards", "Use this computer's smart card readers"),
    (ID_MIC, "Microphone", "Record from this computer"),
    (ID_WEBAUTHN, "WebAuthn", "Windows Hello and security keys"),
    (ID_BMP, "Persistent bitmap caching", "Uses less bandwidth for repeated images"),
    (ID_RECON, "Reconnect if the connection is dropped", "Tries again after a network problem"),
    (ID_ADMIN, "Admin mode", "Connect to the administrative session"),
];

unsafe extern "system" fn panel_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        // always to the main window, also while the form is in the drawer
        WM_COMMAND | WM_HSCROLL => {
            let note = (w.0 >> 16) as u32;
            // a text box got or lost the focus: its frame changes colour
            if m == WM_COMMAND && (note == 0x100 || note == 0x200) { let _ = InvalidateRect(Some(h), None, false); }
            SendMessageW(ST.with(|s| s.borrow().main), m, Some(w), Some(l))
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(h, &mut rc);
            let mem = CreateCompatibleDC(Some(dc));
            let bmp = CreateCompatibleBitmap(dc, rc.right.max(1), rc.bottom.max(1));
            let ob = SelectObject(mem, HGDIOBJ(bmp.0));
            paint_form(mem, rc);
            let _ = BitBlt(dc, 0, 0, rc.right, rc.bottom, Some(mem), 0, 0, SRCCOPY);
            SelectObject(mem, ob);
            let _ = DeleteObject(HGDIOBJ(bmp.0));
            let _ = DeleteDC(mem);
            let _ = EndPaint(h, &ps);
            LRESULT(0)
        }
        // a click on the frame around a text box goes to the text box
        WM_LBUTTONDOWN => {
            let (x, y) = ((l.0 & 0xffff) as i16 as i32, ((l.0 >> 16) & 0xffff) as i16 as i32);
            let hit = LAYOUT.with(|k| k.borrow().it.iter().find_map(|i| match i {
                It::Field(r, id) if x >= r.left && x < r.right && y >= r.top && y < r.bottom => Some(*id), _ => None }));
            if let Some(id) = hit { let _ = SetFocus(Some(ctl(h, id))); }
            LRESULT(0)
        }
        WM_VSCROLL => {
            let mut si = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_ALL, ..Default::default() };
            let _ = GetScrollInfo(h, SB_VERT, &mut si);
            let to = match SCROLLBAR_COMMAND((w.0 & 0xffff) as i32) {
                SB_LINEUP => si.nPos - sc(40), SB_LINEDOWN => si.nPos + sc(40),
                SB_PAGEUP => si.nPos - si.nPage as i32, SB_PAGEDOWN => si.nPos + si.nPage as i32,
                SB_THUMBTRACK | SB_THUMBPOSITION => si.nTrackPos,
                _ => return LRESULT(0),
            };
            scroll_form(to);
            LRESULT(0)
        }
        // labels and text boxes always get a solid background
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let hdc = HDC(w.0 as *mut c_void);
            let c = HWND(l.0 as *mut c_void);
            let p = pal();
            let id = GetDlgCtrlID(c) as isize;
            let bg = if m == WM_CTLCOLORSTATIC { behind(c) } else { p.surface };
            SetTextColor(hdc, match id { ID_SIZELBL | ID_DSTAT => p.nav_active_text, ID_SUMMARY => p.muted, _ => p.text });
            SetBkMode(hdc, OPAQUE);
            SetBkColor(hdc, bg);
            LRESULT(static_brush(bg).0 as isize)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

// a frame around a text box; red while the text box has the focus
unsafe fn paint_field(dc: HDC, r: RECT, edit: HWND) {
    let p = pal();
    round_box(dc, r, Some(p.surface), Some(if GetFocus() == edit { p.accent } else { p.border }), sc(8));
}

unsafe fn paint_form(dc: HDC, rc: RECT) {
    let p = pal();
    fill_col(dc, rc, if drawer_open() { p.surface } else { p.bg });
    SetBkMode(dc, TRANSPARENT);
    let lay = LAYOUT.with(|l| l.borrow().clone());
    for i in &lay.it {
        match i {
            It::Card(r, tint) => round_box(dc, *r, Some(if *tint { p.sel_bg } else { p.surface }), Some(if *tint { p.hover_border } else { p.border }), sc(12)),
            It::Field(r, id) => paint_field(dc, *r, ctl(host_win(), *id)),
            It::Line(r) => fill_col(dc, *r, p.border),
            It::Text { x, y, right, s, px, weight, face, ink } => {
                SelectObject(dc, HGDIOBJ(ui_font(*px, *weight, face).0));
                let x = if *right { x - text_sz(dc, s).cx } else { *x };
                draw_text(dc, x, *y, s, match ink { Ink::Text => p.text, Ink::Muted => p.muted, Ink::Subtle => p.subtle, Ink::Accent => p.accent });
            }
        }
    }
}

// the gateway fields for a gateway typed on the form; returns the y below them
unsafe fn lay_gateway(l: &mut Lay, h: HWND, x: i32, mut y: i32, w: i32, two: bool) -> i32 {
    let logon = csel(h, ID_GWLOGON).clamp(0, 5);
    let half = if two { (w - 16) / 2 } else { w };
    let next = |y: i32| if two { y } else { y + 58 };
    let x2 = if two { x + half + 16 } else { x };
    l.lab(x, y, "Gateway server");
    l.field(ID_GWSRV, x, y + 18, half);
    y = next(y);
    l.lab(x2, y, "Logon method");
    l.combo(ID_GWLOGON, x2, y + 18, half);
    y += 58;
    match logon {
        3 => { l.lab(x, y, "Gateway access token"); l.field(ID_GWTOK, x, y + 18, w); y += 58; }
        4 => { l.lab(x, y, "Saved credential"); l.combo(ID_GWCRED, x, y + 18, w); y += 58; }
        5 => {
            l.lab(x, y, "Gateway user name");
            l.field(ID_GWUSER, x, y + 18, half);
            y = next(y);
            l.lab(x2, y, "Gateway password");
            l.field(ID_GWPASS, x2, y + 18, half);
            y += 58;
        }
        _ => {}
    }
    l.put(ID_GWBYPASS, x, y, w, 22);
    y + 30
}

// switches one under the other, or in two columns
fn lay_switches(l: &mut Lay, ids: &[isize], x: i32, y: i32, w: i32, cols: i32, hh: i32) -> i32 {
    let cw = (w - 12 * (cols - 1)) / cols;
    for (i, id) in ids.iter().enumerate() {
        let i = i as i32;
        l.put(*id, x + (i % cols) * (cw + 12), y + (i / cols) * (hh + 8), cw, hh);
    }
    y + (ids.len() as i32 + cols - 1) / cols * (hh + 8)
}

// the size slider and colour depth
fn lay_size(l: &mut Lay, x: i32, y: i32, w: i32) -> i32 {
    l.put(ID_SLIDER, x - 8, y, w + 16, 26);
    l.txt(x, y + 30, "640\u{d7}480", 11, 400, Ink::Subtle);
    l.txt_r(x + w / 2 + 28, y + 30, "1280\u{d7}1024", 11, Ink::Subtle);
    l.txt_r(x + w, y + 30, "Full screen", 11, Ink::Subtle);
    l.lab(x, y + 54, "Color Depth");
    let bw = (w - 24) / 4;
    for i in 0..4 { l.put(ID_DEPTH0 + i as isize, x + i * (bw + 8), y + 73, bw, 30); }
    y + 103
}

// the open settings tab; returns the y below it
fn lay_tab(l: &mut Lay, x: i32, y: i32, w: i32, drawer: bool) -> i32 {
    let wide = !drawer && w >= 600;
    let hh = if drawer { 42 } else { 60 };
    match FORM_TAB.with(|t| t.get()) {
        0 if drawer => {
            l.lab(x, y + 6, "Resolution");
            let r = l.r(x + w - 124, y, 124, 26);
            l.it.push(It::Card(r, true));
            l.put(ID_SIZELBL, x + w - 122, y + 2, 120, 22);
            let y = lay_size(l, x, y + 34, w) + 12;
            lay_switches(l, &[ID_MON, ID_BAR], x, y, w, 1, hh)
        }
        0 => {
            let cw = if wide { (w - 16) / 2 } else { w };
            l.card(x, y, cw, 186);
            l.txt(x + 17, y + 15, "Display Configuration", 14, 600, Ink::Text);
            l.txt(x + 17, y + 36, "All the way right is full screen", 12, 400, Ink::Subtle);
            let r = l.r(x + cw - 141, y + 20, 124, 28);
            l.it.push(It::Card(r, true));
            l.put(ID_SIZELBL, x + cw - 139, y + 22, 120, 24);
            lay_size(l, x + 17, y + 64, cw - 34);
            if wide {
                lay_switches(l, &[ID_MON, ID_BAR], x + cw + 16, y, cw, 1, hh);
                y + 198
            } else {
                lay_switches(l, &[ID_MON, ID_BAR], x, y + 198, w, 1, hh)
            }
        }
        1 => {
            let half = if wide { (w - 34 - 16) / 2 } else if drawer { w } else { w - 34 };
            let (ix, iy) = if drawer { (x, y) } else { (x + 17, y + 14) };
            if !drawer { l.card(x, y, w, if wide { 78 } else { 136 }); }
            l.lab(ix, iy, "Remote audio");
            l.combo(ID_AUDIO, ix, iy + 18, half);
            let (kx, ky) = if wide { (ix + half + 16, iy) } else { (ix, iy + 58) };
            l.lab(kx, ky, "Apply Windows key combinations");
            l.combo(ID_KEYB, kx, ky + 18, half);
            let y = if drawer { ky + 62 } else { ky + 76 };
            lay_switches(l, &[ID_PRINT, ID_CLIP, ID_DRIVES, ID_SMART, ID_MIC, ID_WEBAUTHN], x, y, w, if wide { 2 } else { 1 }, hh)
        }
        2 => {
            let cols = if wide { 2 } else { 1 };
            let rows = 6 / cols;
            let (ix, iy, iw) = if drawer { (x, y, w) } else { (x + 17, y + 14, w - 34) };
            if !drawer { l.card(x, y, w, 80 + rows * 26); }
            l.lab(ix, iy, "Connection speed");
            l.combo(ID_PERF, ix, iy + 18, iw.min(420));
            for i in 0..6 { l.put(ID_F0 + i as isize, ix + (i % cols) * (iw / cols), iy + 60 + (i / cols) * 26, iw / cols - 6, 22); }
            let y = if drawer { iy + 66 + rows * 26 } else { y + 92 + rows * 26 };
            lay_switches(l, &[ID_BMP, ID_RECON], x, y, w, if wide { 2 } else { 1 }, hh)
        }
        _ => {
            let (ix, iy, iw) = if drawer { (x, y, w) } else { (x + 17, y + 14, w - 34) };
            if !drawer { l.card(x, y, w, 78); }
            l.lab(ix, iy, "If the computer cannot prove its identity");
            l.combo(ID_AUTH, ix, iy + 18, iw.min(420));
            lay_switches(l, &[ID_ADMIN], x, if drawer { iy + 62 } else { y + 90 }, w, 1, hh)
        }
    }
}

// the row of settings tabs in its frame
fn lay_tabs(l: &mut Lay, x: i32, y: i32, w: i32) -> i32 {
    let widths = [96, 136, 112, 108];
    l.card(x, y, (widths.iter().sum::<i32>() + 10).min(w), 40);
    let mut tx = x + 5;
    for (i, tw) in widths.iter().enumerate() { l.put(ID_TAB0 + i as isize, tx, y + 5, *tw, 30); tx += tw; }
    y + 52
}

unsafe fn layout_form(h: HWND) {
    let host = host_win();
    let page = FORM_PAGE.with(|f| f.get());
    let drawer = drawer_open();
    if host.0.is_null() || LENT.with(|l| l.get()) || !(drawer || matches!(cur_view(), 0 | 5)) { return; }
    let mut wr = RECT::default();
    let _ = GetWindowRect(host, &mut wr);
    let (pw, ph) = (wr.right - wr.left, wr.bottom - wr.top);
    let inline_gw = FORM_GW.with(|c| c.get()) == GW_INLINE;
    let build = |scroll: i32, bar: bool| -> (Lay, i32) {
        let mut l = Lay { scroll, ..Default::default() };
        let full = (pw - if bar { GetSystemMetrics(SM_CXVSCROLL) } else { 0 }) * 96 / dpi();
        if drawer {
            let (x, w) = (20, full - 40);
            l.lab(x, 14, "Friendly Name");
            l.field(ID_FRIENDLY, x, 32, w);
            l.lab(x, 76, "Computer / Server *");
            l.field(ID_SERVER, x, 94, w);
            // credentials
            let up = FORM_CRED.with(|c| c.get()) == CRED_INLINE;
            let ch = if up { 202 } else { 86 };
            l.card(x, 140, w, ch);
            l.txt(x + 15, 153, "Credentials", 13, 600, Ink::Text);
            l.combo(ID_USER, x + 15, 178, w - 30);
            if up {
                l.lab(x + 15, 222, "User name");
                l.field(ID_UPWD_USER, x + 15, 240, w - 30);
                l.lab(x + 15, 280, "Password");
                l.field(ID_UPWD_PASS, x + 15, 298, w - 30);
            }
            // gateway: the card is as high as the fields need
            let y = 140 + ch + 12;
            let mut g = Lay { scroll, ..Default::default() };
            g.txt(x + 15, y + 13, "RD Gateway", 13, 600, Ink::Text);
            g.combo(ID_GWSEL, x + 15, y + 38, w - 30);
            let end = if inline_gw { lay_gateway(&mut g, h, x + 15, y + 82, w - 30, false) } else { y + 86 };
            l.card(x, y, w, end - y);
            l.it.append(&mut g.it);
            l.put.append(&mut g.put);
            // settings of this device
            let y = end + 12;
            let mut g = Lay { scroll, ..Default::default() };
            g.txt(x + 15, y + 13, "Device Settings", 13, 600, Ink::Text);
            g.txt_r(x + w - 15, y + 14, "For this device only", 12, Ink::Subtle);
            let tw = (w - 30 - 18) / 4;
            for i in 0..4 { g.put(ID_TAB0 + i as isize, x + 15 + i * (tw + 6), y + 40, tw, 28); }
            let end = lay_tab(&mut g, x + 15, y + 84, w - 30, true) + 8;
            l.card(x, y, w, end - y);
            l.it.append(&mut g.it);
            l.put.append(&mut g.put);
            return (l, end + 16);
        }
        let (x, w) = (CONTENT_X - SIDE_W - 1, full - (CONTENT_X - SIDE_W - 1) - 24);
        let y = if page == PAGE_SET { 8 } else {
            let mut g = Lay { scroll, ..Default::default() };
            let (gx, gw) = (x + 20, w - 40);
            let f = (gw - 32) / 3;
            for (i, (t, id)) in [("Computer / Server", ID_SERVER), ("User name", ID_UPWD_USER), ("Password", ID_UPWD_PASS)].into_iter().enumerate() {
                let fx = gx + i as i32 * (f + 16);
                g.lab(fx, 24, t);
                g.field(id, fx, 43, f);
            }
            g.line(gx, 90, gw);
            g.icon(gx, 108, "\u{EA18}");
            g.txt(gx + 24, 106, "RD Gateway", 13, 600, Ink::Text);
            g.combo(ID_GWSEL, gx + gw - 220, 100, 220);
            let y = if inline_gw { lay_gateway(&mut g, h, gx, 146, gw, true) } else { 144 };
            g.icon(gx, y + 8, "\u{E950}");
            g.put(ID_SUMMARY, gx + 24, y + 7, gw - 24 - 240, 20);
            g.put(ID_SAVEAS, gx + gw - 224, y, 118, 32);
            g.put(ID_CONNECT, gx + gw - 98, y, 98, 32);
            l.card(x, 8, w, y + 52 - 8);
            l.it.append(&mut g.it);
            l.put.append(&mut g.put);
            let y = y + 74;
            l.txt(x, y, "Session Settings", 14, 600, Ink::Text);
            l.txt(x, y + 22, "Used only by Quick Connect. Defaults for new devices are under Settings.", 12, 400, Ink::Subtle);
            y + 46
        };
        let y = lay_tabs(&mut l, x, y, w);
        let mut y = lay_tab(&mut l, x, y, w, false);
        if page == PAGE_SET {
            l.txt(x, y + 16, "Appearance", 14, 600, Ink::Text);
            l.card(x, y + 42, w, 64);
            l.txt(x + 17, y + 65, "Theme", 13, 400, Ink::Text);
            l.combo(ID_THEMESEL, x + w - 217, y + 58, 200);
            y += 130;
            l.txt(x, y, "About", 14, 600, Ink::Text);
            l.card(x, y + 26, w, 66);
            l.txt(x + 17, y + 41, concat!("rusty-mstsc ", env!("CARGO_PKG_VERSION")), 13, 600, Ink::Text);
            l.txt(x + 17, y + 61, "Logs are kept for 7 days.", 12, 400, Ink::Subtle);
            l.put(ID_LOGLAST, x + w - 17 - 150 - 10 - 116, y + 43, 116, 32);
            l.put(ID_LOGDIR, x + w - 17 - 150, y + 43, 150, 32);
            y += 104;
        }
        (l, y + 12)
    };
    // the height decides whether a scroll bar is needed, and that changes the width
    let bar = sc(build(0, false).1) > ph;
    let total = sc(build(0, bar).1);
    let scroll = FORM_SCROLL.with(|s| s.get()).clamp(0, (total - ph).max(0));
    FORM_SCROLL.with(|s| s.set(scroll));
    let lay = build(scroll, bar).0;
    let si = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_RANGE | SIF_PAGE | SIF_POS, nMin: 0, nMax: (total - 1).max(0), nPage: ph.max(0) as u32, nPos: scroll, nTrackPos: 0 };
    SetScrollInfo(host, SB_VERT, &si, true);
    if LAYOUT.with(|k| *k.borrow() == lay) { return; }
    let put = lay.put.clone();
    LAYOUT.with(|k| *k.borrow_mut() = lay);
    let mut c = GetWindow(host, GW_CHILD).unwrap_or_default();
    while !c.0.is_null() {
        let id = GetDlgCtrlID(c) as isize;
        let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOREDRAW;
        let _ = match put.iter().find(|(i, _)| *i == id) {
            Some((_, r)) => SetWindowPos(c, None, r.left, r.top, r.right - r.left, r.bottom - r.top, flags | SWP_SHOWWINDOW),
            None => SetWindowPos(c, None, 0, 0, 0, 0, flags | SWP_NOMOVE | SWP_NOSIZE | SWP_HIDEWINDOW),
        };
        c = GetWindow(c, GW_HWNDNEXT).unwrap_or_default();
    }
    repaint_tree(host);
}

unsafe fn scroll_form(to: i32) {
    FORM_SCROLL.with(|s| s.set(to));
    layout_form(ST.with(|s| s.borrow().main));
}
// the mouse wheel over the form scrolls it (and does not change a drop-down list by accident)
unsafe fn wheel_form(msg: &MSG) -> bool {
    let host = host_win();
    let mut r = RECT::default();
    if msg.message != WM_MOUSEWHEEL || !IsWindowVisible(host).as_bool() || GetWindowRect(host, &mut r).is_err() { return false; }
    if msg.pt.x < r.left || msg.pt.x >= r.right || msg.pt.y < r.top || msg.pt.y >= r.bottom { return false; }
    let f = GetFocus();
    if class_is(f, "combobox") && SendMessageW(f, 0x157, None, None).0 != 0 { return false; } // CB_GETDROPPEDSTATE
    let d = ((msg.wParam.0 >> 16) & 0xffff) as i16 as i32;
    scroll_form(FORM_SCROLL.with(|s| s.get()) - d * sc(60) / 120);
    true
}
// after the Tab key: scrolls to the control that has the focus
unsafe fn show_focus() {
    let (f, host) = (GetFocus(), host_win());
    if GetParent(f).unwrap_or_default() != host { return; }
    let r = rect_in_parent(f);
    let mut c = RECT::default();
    let _ = GetClientRect(host, &mut c);
    let s = FORM_SCROLL.with(|s| s.get());
    if r.top < sc(30) { scroll_form(s + r.top - sc(30)); }
    else if r.bottom > c.bottom - sc(12) { scroll_form(s + r.bottom - c.bottom + sc(12)); }
}

unsafe fn create_controls(h: HWND) {
    let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX {
        dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_BAR_CLASSES | ICC_LINK_CLASS });
    let hi = GetModuleHandleW(None).unwrap();
    let arrow = LoadCursorW(None, IDC_ARROW).unwrap(); // without one the busy cursor from the start stays on
    for (name, proc) in [(w!("RmPanel"), panel_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT), (w!("RmDrawer"), drawer_proc), (w!("RmShade"), shade_proc)] {
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: name, hCursor: arrow, ..Default::default() });
    }
    ST.with(|s| s.borrow_mut().font = ui_font(12, 400, "Segoe UI"));
    let p = CreateWindowExW(WS_EX_CONTROLPARENT, w!("RmPanel"), w!(""), WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS | WS_VSCROLL,
        0, 0, 10, 10, Some(h), None, Some(hi.into()), None).unwrap();
    // the drawer and the shade over the main window belong to the main window: they stay above it and are minimised with it
    let d = CreateWindowExW(WS_EX_CONTROLPARENT, w!("RmDrawer"), w!("Edit Device"), WS_POPUP | WS_CLIPCHILDREN,
        0, 0, 10, 10, Some(h), None, Some(hi.into()), None).unwrap();
    let shade = CreateWindowExW(WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("RmShade"), w!(""), WS_POPUP,
        0, 0, 10, 10, Some(h), None, Some(hi.into()), None).unwrap();
    let _ = SetLayeredWindowAttributes(shade, COLORREF(0), 128, LWA_ALPHA);
    WINS.with(|w| w.set((p.0 as isize, d.0 as isize, shade.0 as isize)));
    ST.with(|s| s.borrow_mut().panels = vec![p, d]);

    let t = WS_TABSTOP.0;
    let (chk, dl, ed) = (3 | t, 3 | WS_VSCROLL.0 | t, 0x80 | t);
    // "Edit" without a border of its own: the form paints the frame
    let edit = |id: isize, pass: bool, hint: &str| {
        let c = mk(p, "Edit", "", ed | if pass { 0x20 } else { 0 }, 0, 0, 10, 18, id);
        let cue = wide(hint);
        SendMessageW(c, 0x1501, Some(WPARAM(1)), Some(LPARAM(cue.as_ptr() as isize))); // EM_SETCUEBANNER
    };
    // created in the order the Tab key follows
    edit(ID_FRIENDLY, false, "Optional");
    edit(ID_SERVER, false, "10.0.12.45 or pc.example.com");
    mk(p, "COMBOBOX", "", dl, 0, 0, 10, 200, ID_USER);
    edit(ID_UPWD_USER, false, "DOMAIN\\username");
    edit(ID_UPWD_PASS, true, "Password");
    mk(p, "COMBOBOX", "", dl, 0, 0, 10, 200, ID_GWSEL);
    edit(ID_GWSRV, false, "gateway.example.com");
    combo_fill(mk(p, "COMBOBOX", "", dl, 0, 0, 10, 200, ID_GWLOGON), &GW_LOGON, 0);
    edit(ID_GWTOK, true, "Access token");
    mk(p, "COMBOBOX", "", dl, 0, 0, 10, 200, ID_GWCRED);
    edit(ID_GWUSER, false, "DOMAIN\\username");
    edit(ID_GWPASS, true, "Password");
    mk(p, "BUTTON", "Bypass RD Gateway for local addresses", chk, 0, 0, 10, 20, ID_GWBYPASS);
    mk(p, "STATIC", "", 0x4000, 0, 0, 10, 20, ID_SUMMARY); // SS_ENDELLIPSIS
    mk(p, "BUTTON", "Save as Device", t, 0, 0, 10, 30, ID_SAVEAS);
    mk(p, "BUTTON", "Connect", 1 | t, 0, 0, 10, 30, ID_CONNECT);
    for (i, n) in TAB_NAMES.iter().enumerate() { mk(p, "BUTTON", n, t, 0, 0, 10, 30, ID_TAB0 + i as isize); }
    let sl = mk(p, "msctls_trackbar32", "", 0x10 | t, 0, 0, 10, 26, ID_SLIDER); // TBS_NOTICKS
    SendMessageW(sl, 0x406, Some(WPARAM(1)), Some(LPARAM(8 << 16)));
    SendMessageW(sl, 0x405, Some(WPARAM(1)), Some(LPARAM(8)));
    mk(p, "STATIC", "Full screen", 0x201, 0, 0, 10, 20, ID_SIZELBL); // centred
    for (i, n) in DEPTHS.iter().enumerate() { mk(p, "BUTTON", n, t, 0, 0, 10, 30, ID_DEPTH0 + i as isize); }
    // the chosen depth lives in a list that is never shown; the four buttons set it
    combo_fill(mk(p, "COMBOBOX", "", 3, 0, 0, 10, 100, ID_COLOR), &DEPTHS, 3);
    combo_fill(mk(p, "COMBOBOX", "", dl, 0, 0, 10, 200, ID_AUDIO), &["Play on this computer", "Play on remote computer", "Do not play"], 0);
    combo_fill(mk(p, "COMBOBOX", "", dl, 0, 0, 10, 200, ID_KEYB), &["On the local computer", "On the remote computer", "Only when using the full screen"], 2);
    combo_fill(mk(p, "COMBOBOX", "", dl, 0, 0, 10, 200, ID_PERF), &["Detect connection quality automatically", "Modem (56 kbps)", "Low-speed broadband (256 kbps - 2 Mbps)",
        "Satellite (2 Mbps - 16 Mbps with high latency)", "High-speed broadband (2 Mbps - 10 Mbps)",
        "WAN (10 Mbps or higher with high latency)", "LAN (10 Mbps or higher)"], 0);
    for (i, n) in ["Desktop background", "Font smoothing", "Desktop composition", "Show window contents while dragging", "Menu and window animation", "Visual styles"].iter().enumerate() {
        mk(p, "BUTTON", n, chk, 0, 0, 10, 20, ID_F0 + i as isize);
    }
    combo_fill(mk(p, "COMBOBOX", "", dl, 0, 0, 10, 200, ID_AUTH), &["Connect and don't warn me", "Do not connect", "Warn me"], 2);
    for (id, name, _) in SWITCHES { mk(p, "BUTTON", name, chk, 0, 0, 10, 40, id); }
    apply_preset(h, 0);
    for id in [ID_BAR, ID_WEBAUTHN, ID_PRINT, ID_CLIP, ID_BMP, ID_RECON] { set_check(h, id, true); }
    combo_fill(mk(p, "COMBOBOX", "", dl, 0, 0, 10, 100, ID_THEMESEL), &["Light", "Dark"], DARK.with(|d| d.get()) as usize);
    mk(p, "BUTTON", "Open last log", t, 0, 0, 10, 30, ID_LOGLAST);
    mk(p, "BUTTON", "Open logs folder", t, 0, 0, 10, 30, ID_LOGDIR);
    // the drawer's own bars
    mk(d, "STATIC", "Edit Device", 0x200, 20, 16, 130, 32, ID_DTITLE);
    SendMessageW(ctl(h, ID_DTITLE), WM_SETFONT, Some(WPARAM(ui_font(16, 600, "Segoe UI").0 as usize)), Some(LPARAM(1)));
    mk(d, "STATIC", "", 0, 156, 16, 230, 34, ID_DSTAT);
    mk(d, "BUTTON", "\u{E711}", t, 0, 0, 30, 30, ID_CLOSEX);
    mk(d, "BUTTON", "Save & Connect", t, 0, 0, 10, 32, ID_SAVEGO);
    mk(d, "BUTTON", "Cancel", t, 0, 0, 10, 32, ID_CANCELBTN);
    mk(d, "BUTTON", "Save", t, 0, 0, 10, 32, ID_SAVEBTN);
    // a slightly larger font on the form, and drop-down lists as high as the text boxes
    let f13 = ui_font(13, 400, "Segoe UI");
    let mut c = GetWindow(p, GW_CHILD).unwrap_or_default();
    while !c.0.is_null() {
        SendMessageW(c, WM_SETFONT, Some(WPARAM(f13.0 as usize)), Some(LPARAM(0)));
        if class_is(c, "combobox") { SendMessageW(c, CB_SETITEMHEIGHT, Some(WPARAM(usize::MAX)), Some(LPARAM(sc(26) as isize))); }
        c = GetWindow(c, GW_HWNDNEXT).unwrap_or_default();
    }

    mk(h, "STATIC", "", 0, 166, 652, 224, 18, ID_STATUS);
    mk(h, "STATIC", &format!("rusty-mstsc v{} - GitHub", env!("CARGO_PKG_VERSION")),
        0x0102, 396, 652, 164, 18, ID_LINK); // SS_NOTIFY: makes the label clickable; SS_RIGHT: ends at the right margin
    create_list_controls(h);
    for w in [h, p, d] { skin_children(w); }
    set_view(h, 2); // starts on the device list
}

// ---------- the drawer ----------
unsafe extern "system" fn drawer_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let main = ST.with(|s| s.borrow().main);
    match m {
        WM_COMMAND => SendMessageW(main, m, Some(w), Some(l)),
        WM_CLOSE => { edit_cancel(main); LRESULT(0) }
        WM_CTLCOLORSTATIC => panel_proc(h, m, w, l),
        WM_ERASEBKGND => {
            let p = pal();
            let dc = HDC(w.0 as *mut c_void);
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            fill_col(dc, r, p.surface);
            fill_col(dc, RECT { right: 1, ..r }, p.border);
            fill_col(dc, RECT { top: sc(DRAWER_BAR) - 1, bottom: sc(DRAWER_BAR), ..r }, p.border);
            fill_col(dc, RECT { top: r.bottom - sc(DRAWER_BAR), bottom: r.bottom - sc(DRAWER_BAR) + 1, ..r }, p.border);
            LRESULT(1)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
// the dark layer over the main window; it keeps clicks away from the pages below
unsafe extern "system" fn shade_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_ERASEBKGND => {
            let mut r = RECT::default();
            let _ = GetClientRect(h, &mut r);
            fill_col(HDC(w.0 as *mut c_void), r, COLORREF(0));
            LRESULT(1)
        }
        // a click brings the box or the drawer to the front, when another program's window was in front
        WM_MOUSEACTIVATE => {
            let _ = SetForegroundWindow(top_box().map_or(drawer_win(), |b| b.win));
            LRESULT(MA_NOACTIVATE as isize)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
// the drawer covers the right side of the main window's inside, and the shade the rest
unsafe fn place_drawer(h: HWND) {
    place_box();
    if !drawer_open() || IsIconic(h).as_bool() { return; }
    let (mut c, mut o) = (RECT::default(), POINT::default());
    let _ = GetClientRect(h, &mut c);
    let _ = ClientToScreen(h, &mut o);
    let w = sc(DRAWER_W).min(c.right - sc(40));
    let bar = sc(DRAWER_BAR);
    let _ = SetWindowPos(shade_win(), None, o.x, o.y, c.right - w, c.bottom, SWP_NOACTIVATE | SWP_NOZORDER);
    let _ = SetWindowPos(drawer_win(), None, o.x + c.right - w, o.y, w, c.bottom, SWP_NOACTIVATE | SWP_NOZORDER);
    let _ = MoveWindow(host_win(), 1, bar, w - 1, c.bottom - 2 * bar, false);
    let place = |id: isize, x: i32, y: i32, ww: i32, hh: i32| { let _ = MoveWindow(ctl(h, id), x, y, ww, hh, false); };
    let y = c.bottom - bar + sc(16);
    place(ID_CLOSEX, w - sc(50), sc(17), sc(30), sc(30));
    place(ID_DSTAT, sc(156), sc(16), w - sc(156 + 58), sc(34));
    place(ID_SAVEGO, sc(20), y, sc(140), sc(32));
    place(ID_CANCELBTN, w - sc(20 + 66 + 8 + 72), y, sc(72), sc(32));
    place(ID_SAVEBTN, w - sc(20 + 66), y, sc(66), sc(32));
}
unsafe fn show_drawer(h: HWND, focus: isize) {
    let (host, d) = (host_win(), drawer_win());
    let _ = ShowWindow(host, SW_HIDE);
    let _ = SetParent(host, Some(d));
    set_text(h, ID_DTITLE, if FORM_PAGE.with(|f| f.get()) == PAGE_EDIT { "Edit Device" } else { "Add Device" });
    set_text(h, ID_DSTAT, "");
    FORM_SCROLL.with(|s| s.set(0));
    place_drawer(h);
    layout_form(h);
    let _ = ShowWindow(host, SW_SHOW);
    let _ = ShowWindow(shade_win(), SW_SHOWNOACTIVATE);
    let _ = ShowWindow(d, SW_SHOW);
    let _ = SetWindowPos(d, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
    repaint_tree(d);
    let _ = SetFocus(Some(ctl(h, focus)));
}
unsafe fn hide_drawer(h: HWND) {
    // the main window first, so that Windows does not hand the focus to another program
    if GetForegroundWindow() == drawer_win() { let _ = SetForegroundWindow(h); }
    let _ = ShowWindow(drawer_win(), SW_HIDE);
    let _ = ShowWindow(shade_win(), SW_HIDE);
    let _ = ShowWindow(host_win(), SW_HIDE);
    let _ = SetParent(host_win(), Some(h));
}
// ---------- what the form holds ----------
// everything on the form as a device, so that it can be put back with apply_device
unsafe fn form_device(h: HWND) -> Device {
    quick_cred(h);
    Device {
        name: text(h, ID_SERVER), user: form_cred(h).map(|c| c.user).unwrap_or_default(), friendly: text(h, ID_FRIENDLY), ui: ui_string(h),
        cred: FORM_CRED.with(|c| c.get()), gwid: FORM_GW.with(|c| c.get()),
        cri: inline_cred_string(h), gwi: inline_gw_string(h), ..Default::default()
    }
}
// Quick Connect has no credential list: a typed user name or password is used, otherwise Windows asks
unsafe fn quick_cred(h: HWND) {
    if FORM_PAGE.with(|f| f.get()) != PAGE_QUICK || LENT.with(|l| l.get()) { return; }
    let typed = !text(h, ID_UPWD_USER).trim().is_empty() || !text(h, ID_UPWD_PASS).is_empty();
    FORM_CRED.with(|c| c.set(if typed { CRED_INLINE } else { 0 }));
}
// a saved credential chosen from outside (/v: or a .rdp file) is filled into the two Quick Connect fields
unsafe fn quick_show_cred(h: HWND) {
    if matches!(FORM_CRED.with(|c| c.get()), 0 | CRED_INLINE) { return; }
    if let Some(c) = form_cred(h) { set_text(h, ID_UPWD_USER, &c.user); set_text(h, ID_UPWD_PASS, &c.pass); }
    FORM_CRED.with(|c| c.set(CRED_INLINE));
}
// connects saved devices with the form, then puts back what was on it
unsafe fn lend_form(h: HWND, work: impl FnOnce()) {
    if LENT.with(|l| l.get()) { return work(); }
    let keep = form_device(h);
    LENT.with(|l| l.set(true));
    work();
    apply_device(h, &keep);
    LENT.with(|l| l.set(false));
    layout_form(h);
}
unsafe fn update_summary(h: HWND) {
    let i = slider(h) as usize;
    let size = if i >= 8 { "Full screen".to_string() } else { format!("{}\u{d7}{}", RES[i].0, RES[i].1) };
    set_text(h, ID_SIZELBL, &size);
    let perf = ctl(h, ID_PERF);
    let mut b = [0u16; 128];
    let k = SendMessageW(perf, CB_GETCURSEL, None, None).0.max(0) as usize;
    let n = SendMessageW(perf, CB_GETLBTEXT, Some(WPARAM(k)), Some(LPARAM(b.as_mut_ptr() as isize))).0.clamp(0, 127) as usize;
    let speed = String::from_utf16_lossy(&b[..n]);
    set_text(h, ID_SUMMARY, &format!("{size} \u{b7} {} \u{b7} {}", DEPTHS[csel(h, ID_COLOR).clamp(0, 3) as usize], speed.split(" (").next().unwrap_or("")));
    for i in 0..4 { let _ = InvalidateRect(Some(ctl(h, ID_DEPTH0 + i)), None, false); }
}

// repaints a window and every window inside it (a panel shown again, or a moved control, must be drawn again)
unsafe fn repaint_tree(w: HWND) {
    let _ = RedrawWindow(Some(w), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN | RDW_UPDATENOW);
}

unsafe fn apply_preset(h: HWND, i: usize) {
    for (k, v) in PRESETS[i.min(6)].iter().enumerate() { set_check(h, ID_F0 + k as isize, *v); }
}

unsafe fn apply_hist(h: HWND, e: &Hist) {
    set_text(h, ID_SERVER, &e.server);
    FORM_CRED.with(|c| c.set(cred_id_for_user(&e.user)));
    FORM_GW.with(|c| c.set(gw_id_for_host(&e.gw)));
    update_cred_btns(h);
}
// ================= last-used settings =================
const UI_CHECKS: [isize; 14] = [ID_MON, ID_BAR, ID_PRINT, ID_CLIP, ID_DRIVES, ID_SMART,
    ID_F0, ID_F0 + 1, ID_F0 + 2, ID_F0 + 3, ID_F0 + 4, ID_F0 + 5, ID_BMP, ID_RECON];
const UI_COMBOS: [isize; 5] = [ID_COLOR, ID_AUDIO, ID_KEYB, ID_PERF, ID_AUTH];

unsafe fn set_slider(h: HWND, i: i32) {
    SendMessageW(ctl(h, ID_SLIDER), 0x405, Some(WPARAM(1)), Some(LPARAM(i as isize)));
}
unsafe fn ui_apply(h: HWND, v: &str) {
    let n: Vec<i32> = v.split(',').filter_map(|x| x.parse().ok()).collect();
    let base = 2 + UI_CHECKS.len() + UI_COMBOS.len();
    if n.len() < base { return; }
    if n.len() >= base + 2 {
        set_check(h, ID_MIC, n[base] != 0);
        set_check(h, ID_WEBAUTHN, n[base + 1] != 0);
    }
    set_check(h, ID_ADMIN, n.get(base + 2).is_some_and(|v| *v != 0));
    set_slider(h, n[0].clamp(0, 8));
    for (i, id) in UI_CHECKS.iter().enumerate() { set_check(h, *id, n[2 + i] != 0); }
    for (i, id) in UI_COMBOS.iter().enumerate() { set_csel(h, *id, n[2 + UI_CHECKS.len() + i].max(0)); }
    update_summary(h);
}
// the display, resource and experience settings as one line (also the per-device format)
unsafe fn ui_string(h: HWND) -> String {
    let mut n = vec![slider(h), 0];
    n.extend(UI_CHECKS.iter().map(|id| checked(h, *id) as i32));
    n.extend(UI_COMBOS.iter().map(|id| csel(h, *id)));
    n.extend([ID_MIC, ID_WEBAUTHN, ID_ADMIN].iter().map(|id| checked(h, *id) as i32));
    n.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}
// notes the main window's size; true when it changed. While maximised or minimised, the size it goes back to counts
unsafe fn note_size(h: HWND) -> bool {
    let mut wp = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    if GetWindowPlacement(h, &mut wp).is_err() { return false; }
    let r = wp.rcNormalPosition;
    let max = wp.showCmd == SW_SHOWMAXIMIZED.0 as u32 || (wp.showCmd == SW_SHOWMINIMIZED.0 as u32 && wp.flags.0 & WPF_RESTORETOMAXIMIZED.0 != 0);
    let now = Some(WinSize { w: r.right - r.left, h: r.bottom - r.top, dpi: dpi(), max });
    ST.with(|s| { let mut s = s.borrow_mut(); let changed = s.win != now; s.win = now; changed })
}
// remember current settings (unless from .rdp//f) and write config
unsafe fn persist(h: HWND) {
    note_size(h);
    // the form belongs to Quick Connect or to the Settings page; while it holds one device's settings, those are not kept
    if !ST.with(|s| s.borrow().no_persist) && !LENT.with(|l| l.get()) {
        // admin mode is not a last-used setting: it must be chosen for each connection, or saved with a device
        let v = ui_string(h);
        match FORM_PAGE.with(|f| f.get()) {
            PAGE_QUICK => { let v = v.rsplit_once(',').map(|(rest, _)| format!("{rest},0")).unwrap_or(v); ST.with(|s| s.borrow_mut().ui = v); }
            PAGE_SET => ST.with(|s| s.borrow_mut().defui = v),
            _ => {}
        }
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
unsafe fn rdp_load_path(h: HWND, p: String) -> bool {
    let Some(t) = rdp_read(&p) else { set_error(h, "Cannot read file"); return false };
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
            "username" => {
                set_text(h, ID_UPWD_USER, v.trim());
                set_text(h, ID_UPWD_PASS, "");
                FORM_CRED.with(|c| c.set(if v.trim().is_empty() { 0 } else { CRED_INLINE }));
            }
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
    // A file can name any computer together with one of your user names. A saved password is only used when that computer
    // is already one of your devices with that credential; otherwise the password has to be typed
    let host = split_port(&text(h, ID_SERVER)).0;
    let user = text(h, ID_UPWD_USER);
    let known = ST.with(|s| { let s = s.borrow(); s.devices.iter().filter(|d| split_port(&d.name).0.eq_ignore_ascii_case(&host))
        .find_map(|d| s.creds.iter().find(|c| d.cred != 0 && c.id == d.cred && !user.is_empty() && c.user.eq_ignore_ascii_case(&user)).map(|c| c.id)) });
    if let Some(id) = known { FORM_CRED.with(|c| c.set(id)); }
    // a file cannot switch off the warning about a computer that does not prove who it is
    if csel(h, ID_AUTH) == 0 { set_csel(h, ID_AUTH, 2); }
    let mode = if gum == 4 || gum == 0 { 2 } else if !gh.is_empty() { 1 } else if gum >= 1 { 0 } else { 2 };
    let logon = if !tok.is_empty() || gcs == 5 { 3 } else { match gcs { 0 => 1, 1 => 2, _ => 0 } };
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.gw = GwCfg { mode, host: gh.clone(), logon, bypass: gum == 2, token: tok.clone(), share };
        s.no_persist = true;
    });
    set_check(h, ID_ADMIN, admin);
    FORM_GW.with(|c| c.set(if mode == 1 { GW_INLINE } else { 0 }));
    if mode == 1 {
        set_text(h, ID_GWSRV, &gh);
        set_csel(h, ID_GWLOGON, logon);
        set_text(h, ID_GWTOK, &tok);
        set_check(h, ID_GWBYPASS, gum == 2);
    }
    update_cred_btns(h);
    quick_show_cred(h);
    set_status(h, "");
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
    // already there with the same login (saved by mstsc, for example): leave it as it is
    if read_cred(server).is_some_and(|(u, p)| u.eq_ignore_ascii_case(user) && p.as_deref() == Some(pw)) { return true; }
    let target = wide(&cred_target(server));
    let mut u = wide(user);
    let blob: Vec<u8> = pw.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC, // same as cmdkey /generic:TERMSRV/host; domain type can't be read back
        TargetName: PWSTR(target.as_ptr() as *mut u16),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_ptr() as *mut u8,
        Persist: CRED_PERSIST_SESSION, // gone when you sign out of Windows; the app writes it again for each connection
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
// Edit/Delete state, masked placeholder and hint, so a blank password box doesn't look unsaved
unsafe fn update_cred_btns(h: HWND) {
    refresh_form_combos(h);
}
// DPAPI-encrypt password for "password 51:b:" (current-user scope), hex-encoded
// Windows can take a while over each encryption (on a domain PC that cannot reach its domain, for example), so every
// text is encrypted or decrypted once per run. The app holds these texts in memory anyway
thread_local! {
    static SECRETS: RefCell<Vec<(String, String)>> = const { RefCell::new(vec![]) }; // (text, encrypted hex)
    static DPAPI_MS: std::cell::Cell<u128> = const { std::cell::Cell::new(0) };        // time spent waiting for Windows
}
unsafe fn dpapi_hex(pw: &str) -> Option<String> {
    if let Some(x) = SECRETS.with(|c| c.borrow().iter().find(|(t, _)| t == pw).map(|(_, x)| x.clone())) { return Some(x); }
    let t0 = std::time::Instant::now();
    let r = dpapi_hex_now(pw);
    DPAPI_MS.with(|m| m.set(m.get() + t0.elapsed().as_millis()));
    if let Some(x) = &r { SECRETS.with(|c| c.borrow_mut().push((pw.to_string(), x.clone()))); }
    r
}
unsafe fn dpapi_unhex(hex: &str) -> Option<String> {
    if hex.is_empty() { return None; }
    if let Some(t) = SECRETS.with(|c| c.borrow().iter().find(|(_, x)| x == hex).map(|(t, _)| t.clone())) { return Some(t); }
    let t0 = std::time::Instant::now();
    let r = dpapi_unhex_now(hex);
    DPAPI_MS.with(|m| m.set(m.get() + t0.elapsed().as_millis()));
    if let Some(t) = &r { SECRETS.with(|c| c.borrow_mut().push((t.clone(), hex.to_string()))); }
    r
}
unsafe fn dpapi_hex_now(pw: &str) -> Option<String> {
    let bytes: Vec<u8> = pw.encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
    let inb = CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB::default();
    CryptProtectData(&inb, w!(""), None, None, None, 0, &mut out).ok()?;
    let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize);
    let hex: String = v.iter().map(|b| format!("{:02X}", b)).collect();
    let _ = LocalFree(Some(HLOCAL(out.pbData as *mut c_void)));
    Some(hex)
}

unsafe fn dpapi_unhex_now(hex: &str) -> Option<String> {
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

// a gateway access token in the form the RDP control expects: UTF-16 with a closing zero, encrypted with DPAPI
// for the current user, then base64
unsafe fn gateway_cookie(token: &str) -> Option<String> {
    let bytes: Vec<u8> = token.encode_utf16().chain(Some(0)).flat_map(|c| c.to_le_bytes()).collect();
    let inb = CRYPT_INTEGER_BLOB { cbData: bytes.len() as u32, pbData: bytes.as_ptr() as *mut u8 };
    let mut out = CRYPT_INTEGER_BLOB::default();
    CryptProtectData(&inb, PCWSTR::null(), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
    let r = base64(std::slice::from_raw_parts(out.pbData, out.cbData as usize));
    let _ = LocalFree(Some(HLOCAL(out.pbData as *mut c_void)));
    Some(r)
}
fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            o.push(if i <= c.len() { T[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    o
}

// admin mode for the next connection: the check box, or /admin given for the whole run
unsafe fn admin_mode(h: HWND) -> bool { checked(h, ID_ADMIN) || ST.with(|s| s.borrow().admin) }
// earlier versions wrote temporary .rdp files with the gateway token in plain text: remove any left behind
fn sweep_temps() {
    let Ok(dir) = std::fs::read_dir(std::env::temp_dir()) else { return };
    for e in dir.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if !(n.starts_with("rusty-mstsc-") && n.ends_with(".rdp")) { continue; }
        let old = e.metadata().and_then(|m| m.modified()).ok()
            .and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() > 60);
        if old { let _ = std::fs::remove_file(e.path()); }
    }
}


unsafe fn dget(d: HWND, id: isize) -> HWND { GetDlgItem(Some(d), id as i32).unwrap_or_default() }
unsafe fn dtext(d: HWND, id: isize) -> String {
    let mut b = vec![0u16; 32768];
    let n = GetWindowTextW(dget(d, id), &mut b);
    String::from_utf16_lossy(&b[..n as usize])
}
unsafe fn dchk(d: HWND, id: isize) -> bool { SendMessageW(dget(d, id), BM_GETCHECK, None, None).0 == 1 }

// ================= auto-update (GitHub releases via curl.exe) =================
// config.txt: update=<owner>/<repo>   (or full URL returning GitHub-release-style JSON)
// a release for Windows has an asset ending .exe and one ending .sha256 (SHA-256 hex); others (macOS only) are skipped
use std::os::windows::process::CommandExt;
use std::sync::Mutex;
static UPD: Mutex<Option<Update>> = Mutex::new(None); // a newer version, until the main window has asked about it
// `notes`: the release notes from the newest version back to the one after this copy; `page`: where to read them on GitHub
struct Update { ver: String, exe: String, sha: String, notes: Vec<Release>, page: String }

fn curl_run(args: &[&str]) -> Option<std::process::Output> {
    let o = std::process::Command::new(sys_exe("curl.exe"))
        // -q: no .curlrc; https only, also after a redirect; nothing larger than 100 MB
        .args(["-q", "-sSfL", "--proto", "=https", "--proto-redir", "=https", "--max-filesize", "104857600", "--max-time", "120", "-H", "User-Agent: rusty-mstsc"])
        .args(args).creation_flags(0x0800_0000).output().ok()?;
    if o.status.success() { Some(o) } else { None }
}
fn curl_text(url: &str) -> Option<String> {
    let o = curl_run(&["-H", "Accept: application/vnd.github+json", url])?;
    Some(String::from_utf8_lossy(&o.stdout).into_owned())
}
// ---- JSON, as much as the answers of GitHub need
enum Json { Null, Bool(bool), Num, Str(String), List(Vec<Json>), Map(Vec<(String, Json)>) }
impl Json {
    fn parse(s: &str) -> Option<Json> {
        let mut at = 0;
        Self::value(s.as_bytes(), &mut at, 0)
    }
    fn get(&self, key: &str) -> &Json {
        match self { Json::Map(m) => m.iter().find(|x| x.0 == key).map_or(&Json::Null, |x| &x.1), _ => &Json::Null }
    }
    fn str(&self) -> &str { if let Json::Str(s) = self { s } else { "" } }
    fn list(&self) -> &[Json] { if let Json::List(l) = self { l } else { &[] } }
    fn space(b: &[u8], i: &mut usize) { while b.get(*i).is_some_and(|c| c.is_ascii_whitespace()) { *i += 1; } }
    fn value(b: &[u8], i: &mut usize, depth: u32) -> Option<Json> {
        if depth > 40 { return None; }
        Self::space(b, i);
        match *b.get(*i)? {
            b'"' => Self::string(b, i).map(Json::Str),
            open @ (b'[' | b'{') => {
                let end = if open == b'[' { b']' } else { b'}' };
                let (mut l, mut m) = (vec![], vec![]);
                *i += 1;
                loop {
                    Self::space(b, i);
                    if *b.get(*i)? == end { *i += 1; break; }
                    if open == b'{' {
                        let k = Self::string(b, i)?;
                        Self::space(b, i);
                        if *b.get(*i)? != b':' { return None; }
                        *i += 1;
                        m.push((k, Self::value(b, i, depth + 1)?));
                    } else { l.push(Self::value(b, i, depth + 1)?); }
                    Self::space(b, i);
                    match *b.get(*i)? { b',' => *i += 1, c if c == end => {} _ => return None }
                }
                Some(if open == b'[' { Json::List(l) } else { Json::Map(m) })
            }
            _ => {
                // true, false, null or a number
                let from = *i;
                while b.get(*i).is_some_and(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'+' | b'.')) { *i += 1; }
                match &b[from..*i] { b"" => None, b"true" => Some(Json::Bool(true)), b"false" => Some(Json::Bool(false)), b"null" => Some(Json::Null), _ => Some(Json::Num) }
            }
        }
    }
    fn string(b: &[u8], i: &mut usize) -> Option<String> {
        if *b.get(*i)? != b'"' { return None; }
        *i += 1;
        let hex = |at: usize| b.get(at..at + 4).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u16::from_str_radix(h, 16).ok());
        let mut out: Vec<u8> = vec![];
        loop {
            let c = *b.get(*i)?;
            *i += 1;
            match c {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let e = *b.get(*i)?;
                    *i += 1;
                    match e {
                        b'n' => out.push(b'\n'),
                        b't' => out.push(b'\t'),
                        b'r' | b'b' | b'f' => {}
                        b'u' => {
                            // characters such as emoji come as two halves
                            let mut u = vec![hex(*i)?];
                            *i += 4;
                            if (0xD800..0xDC00).contains(&u[0]) && b.get(*i..*i + 2) == Some(b"\\u") { u.push(hex(*i + 2)?); *i += 6; }
                            out.extend(String::from_utf16_lossy(&u).bytes());
                        }
                        _ => out.push(e),
                    }
                }
                _ => out.push(c),
            }
        }
    }
}

// one GitHub release; `text` is what its author wrote, in Markdown
struct Release { ver: String, date: String, text: String }
fn release_of(j: &Json) -> Option<Release> {
    let ver = j.get("tag_name").str().trim_start_matches('v').to_string();
    if ver.is_empty() || matches!(j.get("prerelease"), Json::Bool(true)) || matches!(j.get("draft"), Json::Bool(true)) { return None; }
    Some(Release { ver, date: j.get("published_at").str().chars().take(10).collect(), text: j.get("body").str().to_string() })
}
// the https addresses of the files of a release that end with `end`
fn files_of<'a>(j: &'a Json, end: &str) -> Vec<&'a str> {
    j.get("assets").list().iter().map(|a| a.get("browser_download_url").str()).filter(|u| u.starts_with("https://") && u.to_lowercase().ends_with(end)).collect()
}
// the program for Windows and its checksum; None for a release without them. A release can also have files for macOS
// with a checksum of their own: name.exe.sha256 or name.sha256 belongs to name.exe, any other only when it is the only one
fn windows_files(j: &Json) -> Option<(String, String)> {
    let exe = *files_of(j, ".exe").first()?;
    let sums = files_of(j, ".sha256");
    let is = |u: &str, name: &str| u.to_lowercase() == format!("{}.sha256", name.to_lowercase());
    let sum = sums.iter().find(|u| is(u, exe)).or_else(|| sums.iter().find(|u| is(u, &exe[..exe.len() - 4])))
        .or(if sums.len() == 1 { sums.first() } else { None })?;
    Some((exe.to_string(), sum.to_string()))
}
// what to offer, from the answer about the latest release. When that one is not for Windows, the releases before it
// are looked at: the 10 newest, and once more the 30 newest when there is none for Windows among them
fn find_update(repo: Option<&str>, have: &str, latest: &Json, fetch: impl Fn(&str) -> Option<String>) -> Option<Update> {
    let make = |j: &Json, (exe, sha): (String, String), ver: String, notes: Vec<Release>| {
        let mut page = j.get("html_url").str().to_string();
        if notes.len() > 1 { page = page.split("/tag/").next().unwrap_or("").to_string(); } // the list of all releases
        if !page.starts_with("https://") { page.clear(); }
        Update { ver, exe, sha, notes, page }
    };
    if let (Some(newest), Some(files)) = (release_of(latest), windows_files(latest)) {
        if !is_newer(&newest.ver, have) { return None; }
        let ver = newest.ver.clone();
        let notes = match repo { Some(r) => with_skipped(r, have, newest, fetch), None => vec![newest] };
        return Some(make(latest, files, ver, notes));
    }
    let repo = repo?;
    for n in [10, 30] {
        let Json::List(l) = Json::parse(&fetch(&format!("https://api.github.com/repos/{repo}/releases?per_page={n}"))?)? else { return None };
        // macOS can have version numbers of its own: only releases with a Windows program count
        let found = l.iter().filter_map(|j| Some((release_of(j)?, windows_files(j)?, j))).max_by_key(|x| ver_parts(&x.0.ver));
        let Some((newest, files, j)) = found else { if l.len() < n { return None; } continue };
        if !is_newer(&newest.ver, have) { return None; }
        let mut notes: Vec<Release> = l.iter().filter(|j| !files_of(j, ".exe").is_empty()).filter_map(release_of)
            .filter(|r| is_newer(&r.ver, have) && is_newer(&newest.ver, &r.ver)).collect();
        notes.sort_by_key(|r| std::cmp::Reverse(ver_parts(&r.ver)));
        let ver = newest.ver.clone();
        notes.insert(0, newest);
        notes.truncate(NOTES_MAX);
        return Some(make(j, files, ver, notes));
    }
    None
}
// how many releases there can be from `have` up to `new`. Counted by the last number, when only that one differs
const NOTES_MAX: usize = 10;
fn releases_between(have: &str, new: &str) -> usize {
    let (a, b) = (ver_parts(have), ver_parts(new));
    if a.len() == b.len() && a.len() > 1 && a[..a.len() - 1] == b[..b.len() - 1] { (b[b.len() - 1].saturating_sub(a[a.len() - 1]) as usize).clamp(1, NOTES_MAX) } else { NOTES_MAX }
}
// the notes of the skipped versions too. Only as many releases are asked for as are needed; without an answer the
// notes of the newest version, which are here already, have to do
fn with_skipped(repo: &str, have: &str, newest: Release, fetch: impl Fn(&str) -> Option<String>) -> Vec<Release> {
    let mut n = releases_between(have, &newest.ver);
    let mut older: Vec<Release> = vec![];
    while n > 1 {
        let Some(Json::List(l)) = fetch(&format!("https://api.github.com/repos/{repo}/releases?per_page={n}")).and_then(|b| Json::parse(&b)) else { break };
        let all = l.iter().filter(|j| !files_of(j, ".exe").is_empty()).filter_map(release_of).collect::<Vec<_>>();
        let reached = l.len() < n || all.len() == n || all.iter().any(|r| !is_newer(&r.ver, have));
        older = all.into_iter().filter(|r| is_newer(&r.ver, have) && is_newer(&newest.ver, &r.ver)).collect();
        // pre-releases or releases for macOS took places in the list: once more, with the longest list
        if reached || n == NOTES_MAX { break; }
        n = NOTES_MAX;
    }
    older.sort_by_key(|r| std::cmp::Reverse(ver_parts(&r.ver)));
    older.dedup_by(|a, b| a.ver == b.ver);
    older.insert(0, newest);
    older
}

// ---- release notes: the simple parts of Markdown as lines of text
#[derive(Clone, Copy, PartialEq, Debug)]
enum Note { Version, Head, Text, Bullet(u8), Space }
struct NoteLine { kind: Note, text: String, side: String } // side: the date of a version, or the sign in front of a list entry

// links become their text, pictures, tags and signs for bold text disappear
fn md_inline(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let find = |from: usize, x: char| c[from.min(c.len())..].iter().position(|&y| y == x).map(|k| from + k);
    // the bracket that belongs to the one at `from`: a link can have a picture in it
    let close = |from: usize| {
        let mut depth = 0;
        c[from..].iter().position(|&x| { depth += match x { '[' => 1, ']' => -1, _ => 0 }; depth == 0 }).map(|k| from + k)
    };
    let (mut o, mut i, mut code) = (String::new(), 0, false);
    while i < c.len() {
        let next = c.get(i + 1).copied().unwrap_or(' ');
        match c[i] {
            '`' => code = !code,
            x if code => o.push(x),
            '\\' if next.is_ascii_punctuation() => { o.push(next); i += 1; }
            '*' => { if next == ' ' && (i == 0 || c[i - 1] == ' ') { o.push('*'); } }
            '_' if next == '_' => i += 1,
            '~' if next == '~' => i += 1,
            '[' | '!' => {
                let picture = c[i] == '!';
                let open = if picture { i + 1 } else { i };
                let end = if c.get(open) == Some(&'[') { close(open).filter(|&e| c.get(e + 1) == Some(&'(')).and_then(|e| find(e, ')').map(|z| (e, z))) } else { None };
                if let Some((e, z)) = end {
                    if !picture { o += &md_inline(&c[open + 1..e].iter().collect::<String>()); }
                    i = z;
                } else { o.push(c[i]); }
            }
            '<' if next.is_ascii_alphabetic() || next == '/' || next == '!' => match find(i, '>') {
                Some(e) => {
                    let t: String = c[i + 1..e].iter().collect();
                    if t.starts_with("http") { o += &t; }
                    i = e;
                }
                None => o.push('<'),
            },
            // no control signs, and none that turn the direction of the text around
            x if x.is_control() || matches!(x, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}') => { if x == '\t' { o.push(' '); } }
            x => o.push(x),
        }
        i += 1;
    }
    for (a, b) in [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&nbsp;", " "), ("&amp;", "&")] { o = o.replace(a, b); }
    o.trim().to_string()
}
fn note_lines(list: &[Release]) -> Vec<NoteLine> {
    let line = |kind, text: String, side: &str| NoteLine { kind, text, side: side.to_string() };
    let mut out: Vec<NoteLine> = vec![];
    if list.iter().all(|r| r.text.trim().is_empty()) { return out; }
    for r in list {
        if list.len() > 1 { out.push(line(Note::Version, format!("Version {}", r.ver), &r.date)); }
        let (start, mut fence, mut hidden) = (out.len(), false, false);
        for raw in r.text.chars().take(20_000).collect::<String>().lines() {
            let t = raw.trim();
            // <!-- a comment --> of the author
            if t.starts_with("<!--") { hidden = true; }
            if hidden { if t.contains("-->") { hidden = false; } continue; }
            if t.starts_with("```") { fence = !fence; continue; }
            if fence { if !t.is_empty() { out.push(line(Note::Text, t.chars().filter(|c| !c.is_control()).collect(), "")); } continue; }
            if t.is_empty() { if out.len() > start && out.last().is_some_and(|l| l.kind != Note::Space) { out.push(line(Note::Space, String::new(), "")); } continue; }
            // rules, tables, and the line GitHub adds by itself
            if t.starts_with('|') || (t.len() > 2 && t.chars().all(|c| matches!(c, '-' | '*' | '_' | '=' | ' '))) { continue; }
            let indent = raw.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum::<usize>();
            let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
            let (kind, body, side) = if t.starts_with('#') && t.trim_start_matches('#').starts_with(' ') { (Note::Head, t.trim_matches('#'), "") }
                else if let Some(b) = ["- ", "* ", "+ "].iter().find_map(|x| t.strip_prefix(x)) { (Note::Bullet((indent / 2).min(2) as u8), b, "\u{2022}") }
                else if (1..4).contains(&digits) && t[digits..].starts_with(". ") { (Note::Bullet((indent / 2).min(2) as u8), &t[digits + 2..], &t[..=digits]) }
                else { (Note::Text, t.trim_start_matches("> "), "") };
            let body = md_inline(body);
            if body.is_empty() || body.starts_with("Full Changelog") { continue; }
            // a heading that only repeats the version
            if kind == Note::Head && body.trim_start_matches("Version ").trim_start_matches('v') == r.ver { continue; }
            // the next line of a list entry
            if kind == Note::Text && indent > 0 {
                if let Some(l) = out[start..].last_mut().filter(|l| matches!(l.kind, Note::Bullet(_))) { l.text += " "; l.text += &body; continue; }
            }
            out.push(line(kind, body, side));
        }
        while out.len() > start && out.last().is_some_and(|l| l.kind == Note::Space) { out.pop(); }
        if out.len() == start && list.len() > 1 { out.push(line(Note::Text, "No release notes".into(), "")); }
    }
    if out.len() > 600 { out.truncate(600); out.push(line(Note::Text, "More on GitHub".into(), "")); }
    out
}
fn ver_parts(v: &str) -> Vec<u32> {
    v.trim().trim_start_matches('v').split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty()).filter_map(|x| x.parse().ok()).collect()
}
fn is_newer(a: &str, b: &str) -> bool { ver_parts(a) > ver_parts(b) }

fn check_update(hwnd: isize, src: String) {
    let repo = (!src.starts_with("http")).then(|| src.clone());
    let url = if let Some(r) = &repo { format!("https://api.github.com/repos/{r}/releases/latest") } else { src };
    let Some(body) = curl_text(&url) else { log_line("update check: no answer (offline, blocked, or not an https address)"); return };
    let Some(j) = Json::parse(&body) else { log_line("update check: the answer cannot be read"); return };
    if release_of(&j).is_none() { log_line("update check: the answer has no release"); return; }
    if windows_files(&j).is_none() { log_line("update check: the latest release has no .exe with a .sha256, looking at the ones before it"); }
    let Some(found) = find_update(repo.as_deref(), env!("CARGO_PKG_VERSION"), &j, curl_text) else { return };
    *UPD.lock().unwrap() = Some(found);
    unsafe { let _ = PostMessageW(Some(HWND(hwnd as *mut c_void)), WM_UPDATE_AVAIL, WPARAM(0), LPARAM(0)); }
}

// the downloaded file waits in the app's own folder, not in the shared temp folder
fn update_path() -> std::path::PathBuf { cfg_path().with_file_name("update.exe") }
static UPD_SHA: Mutex<String> = Mutex::new(String::new()); // the published checksum of the file in update_path
fn sha256_of(p: &std::path::Path) -> Option<String> {
    let o = std::process::Command::new(sys_exe("certutil.exe")).args(["-hashfile", p.to_str()?, "SHA256"])
        .creation_flags(0x0800_0000).output().ok()?;
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    let h = out.lines().nth(1)?.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_lowercase();
    is_sha256(&h).then_some(h)
}
fn is_sha256(h: &str) -> bool { h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()) }

fn download_update(hwnd: isize, exe: String, sha: String) {
    let ok = (|| -> Option<()> {
        let tmp = update_path();
        let _ = std::fs::remove_file(&tmp);
        curl_run(&["-o", tmp.to_str()?, &exe])?;
        let want: String = curl_text(&sha)?.split_whitespace().next()?.to_lowercase();
        if !is_sha256(&want) || sha256_of(&tmp)? != want { let _ = std::fs::remove_file(&tmp); return None; }
        *UPD_SHA.lock().unwrap() = want;
        Some(())
    })().is_some();
    unsafe {
        let _ = PostMessageW(Some(HWND(hwnd as *mut c_void)), if ok { WM_UPDATE_READY } else { WM_UPDATE_FAIL }, WPARAM(0), LPARAM(0));
    }
}

// swap running exe (rename is allowed while running), start new one, quit
unsafe fn apply_update(h: HWND) {
    if !confirm_exit(h, true) { set_status(h, "Update postponed"); return; }
    persist(h);
    let tmp = update_path();
    let Ok(cur) = std::env::current_exe() else { set_error(h, "Update failed"); return };
    let old = std::path::PathBuf::from(format!("{}.old", cur.display()));
    let _ = std::fs::remove_file(&old);
    if std::fs::rename(&cur, &old).is_err() { set_error(h, "Update failed: cannot replace exe (permissions?)"); return; }
    if std::fs::copy(&tmp, &cur).is_err() {
        let _ = std::fs::rename(&old, &cur);
        set_error(h, "Update failed: copy error");
        return;
    }
    let _ = std::fs::remove_file(&tmp);
    // checked again in its final place: the file could have been changed while the question above was open
    if sha256_of(&cur).is_none_or(|h| h != *UPD_SHA.lock().unwrap()) {
        let _ = std::fs::remove_file(&cur);
        let _ = std::fs::rename(&old, &cur);
        set_error(h, "Update failed: the downloaded file does not match its checksum");
        return;
    }
    cfg_flush();
    let _ = std::process::Command::new(&cur).spawn();
    let _ = DestroyWindow(h);
}

unsafe fn on_update_avail(h: HWND) {
    let Some(Update { ver, exe, sha, notes, page }) = UPD.lock().unwrap().take() else { return };
    // already installed this version once, but this copy still reports an older one: don't loop
    if ST.with(|s| s.borrow().tried == ver) {
        set_status(h, &format!("v{ver} was installed but this copy still reports v{}. Check the release .exe.", env!("CARGO_PKG_VERSION")));
        return;
    }
    let have = env!("CARGO_PKG_VERSION");
    let lines = note_lines(&notes);
    let mut says = vec![(Say::Title, format!("Update to version {ver}?")), (Say::Text, format!("Version {ver} is available. You have {have}."))];
    if !lines.is_empty() {
        says.push((Say::Notes, if notes.len() > 1 { format!("What's new since {have}") } else { "What's new".into() }));
        NOTES.with(|n| *n.borrow_mut() = NotesView { lines, page, ..Default::default() });
    }
    says.push((Say::Hint, "The app downloads it and then restarts.".into()));
    let go = choice_dialog(h, "\u{E896}", &says, &["Not now", "Download and install"], 0) == 1;
    NOTES.with(|n| *n.borrow_mut() = NotesView::default());
    if go {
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
            // minimised: the control keeps its size
            if w.0 == SIZE_MINIMIZED as usize { return LRESULT(0); }
            if let Ok(c) = GetWindow(h, GW_CHILD) {
                let (cw, ch) = ((l.0 & 0xffff) as i32, ((l.0 >> 16) & 0xffff) as i32);
                let _ = MoveWindow(c, 0, 0, cw, ch, true);
            }
            // debounce: fires once dragging pauses
            SetTimer(Some(h), TIMER_RESIZE, 600, None);
            LRESULT(0)
        }
        WM_TIMER if w.0 == TIMER_RESIZE => {
            let _ = KillTimer(Some(h), TIMER_RESIZE);
            resize_session(h);
            LRESULT(0)
        }
        // now on a monitor with another scaling: take the size Windows suggests (it keeps the window as big as it looked),
        // or fill the new monitor in full screen, and send the new text scaling
        WM_DPICHANGED => {
            let now = (w.0 & 0xffff) as i32;
            let Some((id, multimon, full)) = ST.with(|s| s.borrow_mut().sessions.iter_mut().find(|x| x.win == h).map(|x| {
                x.dpi = now;
                x.last = (0, 0); // also when the size stays the same
                x.retries = 0;
                (x.id, x.multimon, x.before_full.is_some())
            })) else { return LRESULT(0) };
            log_line(&format!("#{id} window is on a monitor with {} % scaling", session_scale(now)));
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let r = if !full { Some(*(l.0 as *const RECT)) }
                else if !multimon && GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() { Some(mi.rcMonitor) }
                else { None };
            if let Some(r) = r { let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); }
            SetTimer(Some(h), TIMER_RESIZE, 600, None);
            LRESULT(0)
        }
        WM_TIMER if w.0 == TIMER_REVEAL => { reveal(h); LRESULT(0) }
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

// full screen on: the session window covers its monitor (or all of them) without a frame. Off: back to how it was.
// The window keeps its own taskbar button, so minimising leaves one icon
unsafe fn set_full(win: HWND, on: bool) {
    let Some((multimon, before)) = ST.with(|s| s.borrow().sessions.iter().find(|x| x.win == win).map(|x| (x.multimon, x.before_full))) else { return };
    if on == before.is_some() { return; }
    let _real = RealPixels::on();
    if on {
        let mut wp = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        if GetWindowPlacement(win, &mut wp).is_err() { return; }
        let r = if multimon {
            let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
            RECT { left: x, top: y, right: x + GetSystemMetrics(SM_CXVIRTUALSCREEN), bottom: y + GetSystemMetrics(SM_CYVIRTUALSCREEN) }
        } else {
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(MonitorFromWindow(win, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() { return; }
            mi.rcMonitor
        };
        let style = GetWindowLongW(win, GWL_STYLE);
        // noted first: the calls below send messages to this window
        ST.with(|s| if let Some(x) = s.borrow_mut().sessions.iter_mut().find(|x| x.win == win) { x.before_full = Some((style, wp)); });
        let frame = (WS_OVERLAPPEDWINDOW | WS_MAXIMIZE).0 as i32;
        SetWindowLongW(win, GWL_STYLE, (style & !frame) | (WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX).0 as i32);
        let _ = SetWindowPos(win, Some(HWND_TOP), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED | SWP_SHOWWINDOW);
    } else if let Some((style, wp)) = before {
        ST.with(|s| if let Some(x) = s.borrow_mut().sessions.iter_mut().find(|x| x.win == win) { x.before_full = None; });
        SetWindowLongW(win, GWL_STYLE, style & !(WS_MAXIMIZE.0 as i32));
        let _ = SetWindowPos(win, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_FRAMECHANGED);
        let _ = SetWindowPlacement(win, &wp);
    }
}

// the resolution for a session that fills `rc`, within what the server accepts (the width must be even)
fn session_size(rc: RECT) -> (i32, i32) { ((rc.right - rc.left).clamp(200, 8192) & !1, (rc.bottom - rc.top).clamp(200, 8192)) }
fn session_scale(dpi: i32) -> i32 { (dpi * 100 / 96).clamp(100, 500) } // text size in percent, as on the monitor of the window

// ask the server to change resolution (IMsRdpClient9, server 8.1+). SmartSizing covers failures.
unsafe fn resize_session(win: HWND) {
    let Some((id, rdp, last, retries, sdpi)) = ST.with(|s| s.borrow().sessions.iter()
        .find(|x| x.win == win && x.dynres).map(|x| (x.id, x.rdp.clone(), x.last, x.retries, x.dpi))) else { return };
    if IsIconic(win).as_bool() || rdp.get_i32("Connected") != 1 { return; }
    let mut rc = RECT::default();
    if GetClientRect(win, &mut rc).is_err() { return; }
    let (w, h) = session_size(rc);
    if (w, h) == last { return; }
    let scale = session_scale(sdpi);
    // width, height, physical w/h (0 = unknown), orientation, desktop scale, device scale
    let mut args = [w.to_v(), h.to_v(), 0.to_v(), 0.to_v(), 0.to_v(), scale.to_v(), 100.to_v()];
    let ok = rdp.invoke("UpdateSessionDisplaySettings", DISPATCH_METHOD, &mut args).is_ok();
    ST.with(|s| if let Some(x) = s.borrow_mut().sessions.iter_mut().find(|x| x.id == id) {
        if ok { x.last = (w, h); x.retries = 0; } else { x.retries = x.retries.saturating_add(1); }
    });
    if ok { log_line(&format!("#{id} display set to {w}x{h} at {scale} %")); }
    // display channel may not be ready right after logon
    else if retries < 5 { SetTimer(Some(win), TIMER_RESIZE, 1500, None); }
    else if retries == 5 { log_line(&format!("#{id} the remote computer does not change its resolution; the picture is scaled to fit instead")); }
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
                    d.ui = ui.clone();
                    d.friendly = friendly.clone();
                    d.gwi = gwi.clone();
                    d.cri = cri.clone();
                }
                None => st.devices.push(Device {
                    name: clean_field(server), user: clean_field(user), gw: clean_field(gw),
                    cred: fc, gwid: fg, ui: ui.clone(), friendly: friendly.clone(), gwi: gwi.clone(), cri: cri.clone(), ..Default::default()
                }),
            }
        }
        st.hist.retain(|x| !x.server.eq_ignore_ascii_case(server));
        st.hist.insert(0, Hist { server: server.into(), user: user.into(), gw: gw.into() });
        st.hist.truncate(15);
    });
    cfg_save();
    refresh_list(h);
    set_text(h, ID_SERVER, server);
}

// quick test: does the name resolve, and does the port accept a TCP connection within 3 s?
fn reach_check(host: &str, port: u16) -> std::result::Result<(), String> {
    use std::net::ToSocketAddrs;
    let addrs: Vec<std::net::SocketAddr> = match (host, port).to_socket_addrs() {
        Ok(a) => a.collect(),
        Err(_) => return Err(format!("Host name not found: {host}")),
    };
    if addrs.is_empty() { return Err(format!("Host name not found: {host}")); }
    let mut last = String::new();
    for a in &addrs {
        match std::net::TcpStream::connect_timeout(a, std::time::Duration::from_secs(3)) {
            Ok(_) => return Ok(()),
            Err(e) => last = e.to_string(),
        }
    }
    Err(format!("Cannot reach host {host}:{port} ({last})"))
}

thread_local! {
    static BOXES: RefCell<Vec<OpenBox>> = const { RefCell::new(vec![]) }; // the open boxes, the newest last
    static DIALOGS: std::cell::Cell<u32> = std::cell::Cell::new(0); // open modal dialogs; failure box waits while > 0
    static FAILS: RefCell<Vec<Fail>> = RefCell::new(vec![]); // waiting for the box
    static NET_IP: RefCell<Option<String>> = RefCell::new(None); // last outside-facing address, for change detection
}

// ---------- boxes: the window they belong to goes dark, and a rounded box opens in its middle ----------
#[derive(Clone, Copy)]
struct OpenBox { win: HWND, shade: HWND, owner: HWND, done: bool, pressed: isize }

fn top_box() -> Option<OpenBox> { BOXES.with(|b| b.borrow().last().copied()) }
unsafe fn is_box(w: HWND) -> bool { class_is(w, "RmChoice") || class_is(w, "RmForm") }
// closes a box; `pressed` is what run_box returns
fn end_box(d: HWND, pressed: isize) {
    BOXES.with(|b| if let Some(x) = b.borrow_mut().iter_mut().find(|x| x.win == d) { x.done = true; x.pressed = pressed; });
}
// a rounded outline; Windows owns the region from here on
unsafe fn size_box(d: HWND, w: i32, h: i32) {
    let _ = SetWindowPos(d, None, 0, 0, w, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
    SetWindowRgn(d, Some(CreateRoundRectRgn(0, 0, w + 1, h + 1, sc(24), sc(24))), true);
}
// the background of a box
unsafe fn paint_box(d: HWND, dc: HDC) {
    let p = pal();
    let mut r = RECT::default();
    let _ = GetClientRect(d, &mut r);
    fill_col(dc, r, p.surface);
    round_box(dc, r, Some(p.surface), Some(p.border), sc(24));
}
// puts the newest box in the middle of its window, and the dark layer over that whole window, title bar included
unsafe fn place_box() {
    let Some(b) = top_box() else { return };
    if IsIconic(b.owner).as_bool() { return; }
    let _real = RealPixels::on(); // DWM only knows real pixels
    let mut m = RECT::default();
    // without the invisible border that Windows adds around a window
    if DwmGetWindowAttribute(b.owner, DWMWA_EXTENDED_FRAME_BOUNDS, &mut m as *mut RECT as *mut c_void, std::mem::size_of::<RECT>() as u32).is_err() {
        let _ = GetWindowRect(b.owner, &mut m);
    }
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(MonitorFromWindow(b.owner, MONITOR_DEFAULTTONEAREST), &mut mi);
    let work = mi.rcWork;
    // Windows 11 rounds the corners of a normal window: the dark layer follows. Windows 10 ignores this
    let round = !IsZoomed(b.owner).as_bool() && GetWindowLongW(b.owner, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
    let v: i32 = if round { 2 } else { 1 };
    let _ = DwmSetWindowAttribute(b.shade, DWMWINDOWATTRIBUTE(33), &v as *const i32 as *const c_void, 4);
    // twice: on a monitor with another scaling the box changes its size when it arrives there
    for _ in 0..2 {
        let mut r = RECT::default();
        let _ = GetWindowRect(b.win, &mut r);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let _ = SetWindowPos(b.win, Some(HWND_TOP), ((m.left + m.right - w) / 2).min(work.right - w).max(work.left),
            ((m.top + m.bottom - h) / 2).min(work.bottom - h).max(work.top), 0, 0, SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    // directly below the box, so above an open drawer
    let _ = SetWindowPos(b.shade, Some(b.win), m.left, m.top, m.right - m.left, m.bottom - m.top, SWP_NOACTIVATE | SWP_SHOWWINDOW);
}
// shows a box and waits until end_box; then the box is gone. `get` reads its values before that.
// Another box can open meanwhile (an update was found, a session window is closed): then this one waits below it
unsafe fn run_box<T>(owner: HWND, d: HWND, focus: isize, get: impl FnOnce(isize) -> T) -> Option<T> {
    let hi = GetModuleHandleW(None).unwrap();
    let main = ST.with(|s| s.borrow().main);
    // a box of a minimised window would stay invisible
    if IsIconic(owner).as_bool() { let _ = ShowWindow(owner, SW_RESTORE); }
    let shade = CreateWindowExW(WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("RmShade"), w!(""), WS_POPUP,
        0, 0, 10, 10, Some(owner), None, Some(hi.into()), None).unwrap();
    let _ = SetLayeredWindowAttributes(shade, COLORREF(0), 128, LWA_ALPHA);
    let below = top_box();
    BOXES.with(|b| b.borrow_mut().push(OpenBox { win: d, shade, owner, done: false, pressed: 0 }));
    DIALOGS.with(|c| c.set(c.get() + 1));
    for w in [Some(main), Some(drawer_win()), Some(owner), below.map(|b| b.win)].into_iter().flatten() { let _ = EnableWindow(w, false); }
    place_box();
    if drawer_open() && owner == main { let _ = ShowWindow(shade_win(), SW_HIDE); } // one dark layer is enough
    let _ = SetForegroundWindow(d);
    let _ = SetFocus(Some(dget(d, focus)));
    let mut msg = MSG::default();
    let state = || BOXES.with(|b| b.borrow().iter().find(|x| x.win == d).copied());
    // the box also disappears when its window does: a session that ends while its question is open
    while IsWindow(Some(d)).as_bool() && state().is_some_and(|b| !b.done) {
        if !GetMessageW(&mut msg, None, 0, 0).as_bool() { PostQuitMessage(0); break; } // the app is closing: the main loop must see it too
        if select_all_key(&msg) { continue; }
        if !IsDialogMessageW(d, &msg).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    let end = state().filter(|b| b.done && IsWindow(Some(d)).as_bool());
    let out = end.map(|b| get(b.pressed));
    BOXES.with(|b| b.borrow_mut().retain(|x| x.win != d));
    DIALOGS.with(|c| c.set(c.get() - 1));
    // the window below first, so that Windows does not hand the focus to another program
    let busy = |w: HWND| BOXES.with(|b| b.borrow().iter().any(|x| x.owner == w));
    if owner != main && !busy(owner) { let _ = EnableWindow(owner, true); }
    let next = match top_box() {
        Some(b) => { let _ = EnableWindow(b.win, true); b.win }
        None => {
            let _ = EnableWindow(main, true);
            let _ = EnableWindow(drawer_win(), true);
            if drawer_open() { place_drawer(main); let _ = ShowWindow(shade_win(), SW_SHOWNOACTIVATE); }
            if owner != main && IsWindow(Some(owner)).as_bool() { owner } else if drawer_open() { drawer_win() } else { main }
        }
    };
    let _ = SetForegroundWindow(next);
    let _ = DestroyWindow(d);
    let _ = DestroyWindow(shade);
    out
}

// ---------- messages and questions ----------
#[derive(Clone, Copy, PartialEq)]
enum Say { Title, Text, Hint, Gap, Notes } // Notes: a heading, a link to GitHub, and below them the text in NOTES
const CHOICE_W: i32 = 460;
const NOTES_W: i32 = 520; // the box is wider with release notes
const CHOICE_LINK: isize = 20;
const CHOICE_NOTES: isize = 21;
const CHOICE_ICON: isize = 1;
const CHOICE_TEXT: isize = 100; // + 1000 for a hint (grey)
const CHOICE_BTN: isize = 10;
const CHOICE_MAIN: isize = 19; // the red button, always the last one

unsafe extern "system" fn choice_proc(d: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_COMMAND => {
            let b = (w.0 & 0xffff) as isize;
            if b == 2 { end_box(d, -1); } // Esc: the same as closing the box
            if b == CHOICE_LINK {
                let page = NOTES.with(|n| n.borrow().page.clone());
                if page.starts_with("https://") { ShellExecuteW(None, w!("open"), &HSTRING::from(page), None, None, SW_SHOWNORMAL); }
                return LRESULT(0);
            }
            if (CHOICE_BTN..=CHOICE_MAIN).contains(&b) {
                // the log opens next to the box, which stays
                if window_text(dget(d, b)) == OPEN_LOG { open_last_log(); return LRESULT(0); }
                end_box(d, b);
            }
            LRESULT(0)
        }
        WM_CLOSE => { end_box(d, -1); LRESULT(0) }
        WM_CTLCOLORSTATIC => {
            let (p, dc) = (pal(), HDC(w.0 as *mut c_void));
            let id = GetDlgCtrlID(HWND(l.0 as *mut c_void)) as isize;
            SetTextColor(dc, if id == CHOICE_ICON { p.accent } else if id >= 1000 { p.muted } else { p.text });
            SetBkColor(dc, p.surface);
            SetDCBrushColor(dc, p.surface);
            LRESULT(GetStockObject(DC_BRUSH).0 as isize)
        }
        WM_ERASEBKGND => {
            let dc = HDC(w.0 as *mut c_void);
            paint_box(d, dc);
            // the frame around the release notes
            let n = dget(d, CHOICE_NOTES);
            if !n.0.is_null() {
                let (p, r) = (pal(), rect_in_parent(n));
                let r = RECT { left: r.left - sc(5), top: r.top - sc(5), right: r.right + sc(5), bottom: r.bottom + sc(5) };
                round_box(dc, r, Some(p.bg), Some(if GetFocus() == n { p.accent } else { p.border }), sc(12));
            }
            LRESULT(1)
        }
        // the wheel scrolls the notes, wherever the mouse is
        WM_MOUSEWHEEL => {
            let n = dget(d, CHOICE_NOTES);
            if !n.0.is_null() { SendMessageW(n, m, Some(w), Some(l)); }
            LRESULT(0)
        }
        _ => DefWindowProcW(d, m, w, l),
    }
}

// ---------- the release notes in the update question: a text that scrolls ----------
#[derive(Default)]
struct NotesView { lines: Vec<NoteLine>, tops: Vec<i32>, height: i32, scroll: i32, page: String }
thread_local! { static NOTES: RefCell<NotesView> = RefCell::new(NotesView::default()); }

// font, distance from the left, space above
unsafe fn note_style(k: Note) -> (HFONT, i32, i32) {
    match k {
        Note::Version => (ui_font(14, 600, "Segoe UI"), 0, sc(22)),
        Note::Head => (ui_font(13, 600, "Segoe UI"), 0, sc(8)),
        Note::Text => (ui_font(13, 400, "Segoe UI"), 0, sc(3)),
        Note::Bullet(n) => (ui_font(13, 400, "Segoe UI"), sc(18 + 16 * n as i32), sc(3)),
        Note::Space => (ui_font(13, 400, "Segoe UI"), 0, sc(5)),
    }
}
const NOTE_WRAP: DRAW_TEXT_FORMAT = DRAW_TEXT_FORMAT(DT_WORDBREAK.0 | DT_NOPREFIX.0 | DT_EDITCONTROL.0);
const NOTE_PAD: i32 = 9;
// where each line goes when the text is `w` wide; returns the height of everything
unsafe fn measure_notes(dc: HDC, w: i32) -> i32 {
    NOTES.with(|n| {
        let mut n = n.borrow_mut();
        let mut y = sc(NOTE_PAD);
        let mut tops = vec![];
        for (i, l) in n.lines.iter().enumerate() {
            let (f, x, above) = note_style(l.kind);
            if i > 0 { y += above; }
            tops.push(y);
            if l.kind == Note::Space { continue; }
            let old = SelectObject(dc, HGDIOBJ(f.0));
            let mut r = RECT { right: (w - 2 * sc(NOTE_PAD) - x).max(sc(40)), ..Default::default() };
            let mut t: Vec<u16> = l.text.encode_utf16().collect();
            DrawTextW(dc, &mut t, &mut r, NOTE_WRAP | DT_CALCRECT);
            SelectObject(dc, old);
            y += r.bottom;
        }
        n.tops = tops;
        n.height = y + sc(NOTE_PAD);
        n.height
    })
}
unsafe fn scroll_notes(h: HWND, to: i32) {
    let mut r = RECT::default();
    let _ = GetClientRect(h, &mut r);
    let (all, s) = NOTES.with(|n| { let mut n = n.borrow_mut(); n.scroll = to.clamp(0, (n.height - r.bottom).max(0)); (n.height, n.scroll) });
    let si = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_RANGE | SIF_PAGE | SIF_POS, nMax: (all - 1).max(0), nPage: r.bottom.max(0) as u32, nPos: s, ..Default::default() };
    SetScrollInfo(h, SB_VERT, &si, true);
    let _ = InvalidateRect(Some(h), None, false);
}
unsafe extern "system" fn notes_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let page = || { let mut r = RECT::default(); let _ = GetClientRect(h, &mut r); r.bottom - sc(30) };
    let at = || NOTES.with(|n| n.borrow().scroll);
    match m {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(h, &mut rc);
            let mem = CreateCompatibleDC(Some(dc));
            let bmp = CreateCompatibleBitmap(dc, rc.right.max(1), rc.bottom.max(1));
            let ob = SelectObject(mem, HGDIOBJ(bmp.0));
            let of = SelectObject(mem, GetStockObject(DEFAULT_GUI_FONT));
            let p = pal();
            fill_col(mem, rc, p.bg);
            SetBkMode(mem, TRANSPARENT);
            NOTES.with(|n| {
                let n = n.borrow();
                let pad = sc(NOTE_PAD);
                for (i, (l, top)) in n.lines.iter().zip(&n.tops).enumerate() {
                    let y = top - n.scroll;
                    if y > rc.bottom { break; }
                    let below = n.tops.get(i + 1).copied().unwrap_or(n.height) - n.scroll;
                    if below < 0 || l.kind == Note::Space { continue; }
                    let (f, x, above) = note_style(l.kind);
                    SelectObject(mem, HGDIOBJ(f.0));
                    if l.kind == Note::Version {
                        // a line between two versions, the date on the right
                        if i > 0 { fill_col(mem, RECT { left: pad, top: y - above / 2, right: rc.right - pad, bottom: y - above / 2 + 1 }, p.border); }
                        let base = text_sz(mem, &l.text).cy;
                        SelectObject(mem, HGDIOBJ(ui_font(12, 400, "Segoe UI").0));
                        let z = text_sz(mem, &l.side);
                        draw_text(mem, rc.right - pad - z.cx, y + (base - z.cy) / 2 + 1, &l.side, p.muted);
                        SelectObject(mem, HGDIOBJ(f.0));
                    }
                    if let Note::Bullet(_) = l.kind { draw_text(mem, pad + x - text_sz(mem, &l.side).cx - sc(6), y, &l.side, p.muted); }
                    SetTextColor(mem, match l.kind { Note::Version => p.nav_active_text, Note::Head => p.text, _ => p.muted });
                    let mut r = RECT { left: pad + x, top: y, right: rc.right - pad, bottom: below.max(y) + sc(20) };
                    let mut t: Vec<u16> = l.text.encode_utf16().collect();
                    DrawTextW(mem, &mut t, &mut r, NOTE_WRAP);
                }
            });
            let _ = BitBlt(dc, 0, 0, rc.right, rc.bottom, Some(mem), 0, 0, SRCCOPY);
            SelectObject(mem, of);
            SelectObject(mem, ob);
            let _ = DeleteObject(HGDIOBJ(bmp.0));
            let _ = DeleteDC(mem);
            let _ = EndPaint(h, &ps);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_MOUSEWHEEL => { scroll_notes(h, at() - ((w.0 >> 16) & 0xffff) as i16 as i32 * sc(60) / 120); LRESULT(0) }
        WM_VSCROLL => {
            let to = match (w.0 & 0xffff) as i32 {
                0 => at() - sc(20),
                1 => at() + sc(20),
                2 => at() - page(),
                3 => at() + page(),
                4 | 5 => {
                    let mut si = SCROLLINFO { cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_TRACKPOS, ..Default::default() };
                    let _ = GetScrollInfo(h, SB_VERT, &mut si);
                    si.nTrackPos
                }
                6 => 0,
                7 => i32::MAX,
                _ => return LRESULT(0),
            };
            scroll_notes(h, to);
            LRESULT(0)
        }
        WM_GETDLGCODE => LRESULT(DLGC_WANTARROWS as isize),
        WM_KEYDOWN => {
            // up, down, page up, page down, home, end
            let to = match w.0 { 0x26 => at() - sc(20), 0x28 => at() + sc(20), 0x21 => at() - page(), 0x22 => at() + page(), 0x24 => 0, 0x23 => i32::MAX, _ => return LRESULT(0) };
            scroll_notes(h, to);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => { let _ = SetFocus(Some(h)); LRESULT(0) }
        // the frame around it shows the focus
        WM_SETFOCUS | WM_KILLFOCUS => { if let Ok(d) = GetParent(h) { let _ = InvalidateRect(Some(d), None, true); } LRESULT(0) }
        _ => DefWindowProcW(h, m, w, l),
    }
}

// shows the box and waits. Returns the index of the button pressed; `closed` is returned for Esc.
// The last button is the red one and has the focus
unsafe fn choice_dialog(owner: HWND, icon: &str, says: &[(Say, String)], buttons: &[&str], closed: usize) -> usize {
    let hi = GetModuleHandleW(None).unwrap();
    let notes = says.iter().any(|s| s.0 == Say::Notes);
    let width = sc(if notes { NOTES_W } else { CHOICE_W });
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(choice_proc), hInstance: hi.into(), lpszClassName: w!("RmChoice"),
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap(), ..Default::default() }); // 2nd call fails harmlessly
    let title = says.first().map(|s| s.1.clone()).unwrap_or_default();
    let d = CreateWindowExW(WS_EX_CONTROLPARENT, w!("RmChoice"), &HSTRING::from(title), WS_POPUP | WS_CLIPCHILDREN,
        0, 0, width, 10, Some(owner), None, Some(hi.into()), None).unwrap();
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = GetMonitorInfoW(MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST), &mut mi);
    let room = mi.rcWork.bottom - mi.rcWork.top - sc(90); // for the text; the buttons always stay on the screen
    let font = |c: HWND, f: HFONT| { SendMessageW(c, WM_SETFONT, Some(WPARAM(f.0 as usize)), Some(LPARAM(0))); };
    let pad = sc(22);
    let dc = GetDC(Some(d));
    let mut y = pad;
    for (i, (kind, t)) in says.iter().enumerate() {
        if *kind == Say::Gap { y += sc(12); continue; }
        if *kind == Say::Notes {
            y += sc(10);
            let c = mk(d, "STATIC", t, 0x80, 0, 0, 10, 10, CHOICE_TEXT + i as isize);
            font(c, ui_font(13, 600, "Segoe UI"));
            let _ = MoveWindow(c, pad, y, width / 2, sc(20), false);
            y += sc(24);
            let inner = width - 2 * pad - 2 * sc(5);
            // as high as the text, up to a limit; about 110 are for the hint and the buttons below
            let all = measure_notes(dc, inner);
            let most = sc(300).min(room - y - sc(30)).max(sc(60));
            let hh = all.min(most);
            if all > hh { measure_notes(dc, inner - GetSystemMetrics(SM_CXVSCROLL)); }
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(notes_proc), hInstance: hi.into(), lpszClassName: w!("RmNotes"),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap(), ..Default::default() }); // 2nd call fails harmlessly
            let c = mk(d, "RmNotes", "Release notes", WS_TABSTOP.0 | if all > hh { WS_VSCROLL.0 } else { 0 }, 0, 0, 10, 10, CHOICE_NOTES);
            theme_scroll(c);
            let _ = MoveWindow(c, pad + sc(5), y + sc(5), inner, hh, false);
            scroll_notes(c, 0);
            if NOTES.with(|n| !n.borrow().page.is_empty()) {
                let old = SelectObject(dc, HGDIOBJ(ui_font(13, 400, "Segoe UI").0));
                let lw = text_sz(dc, "View on GitHub").cx + sc(32);
                SelectObject(dc, old);
                let c = mk(d, "BUTTON", "View on GitHub", WS_TABSTOP.0, 0, 0, 10, 10, CHOICE_LINK);
                let _ = MoveWindow(c, width - pad - lw + sc(6), y - sc(29), lw, sc(26), false);
            }
            y += hh + 2 * sc(5) + sc(10);
            continue;
        }
        let f = match kind { Say::Title => ui_font(16, 600, "Segoe UI"), Say::Text => ui_font(14, 400, "Segoe UI"), _ => ui_font(13, 400, "Segoe UI") };
        let x = if i == 0 { pad + sc(28) } else { pad };
        // the height the text really needs, wrapped lines included
        let old = SelectObject(dc, HGDIOBJ(f.0));
        let mut tr = RECT { right: width - pad - x, ..Default::default() };
        let mut tw: Vec<u16> = t.encode_utf16().collect();
        DrawTextW(dc, &mut tw, &mut tr, DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX | DT_EDITCONTROL);
        SelectObject(dc, old);
        if i > 0 && y + tr.bottom > room { break; } // a very long list: the rest is in the log
        // 0x80: "&" is shown as it is; 0x2000: a long name without spaces wraps, as in the measurement above
        let c = mk(d, "STATIC", t, 0x2080, 0, 0, 10, 10, CHOICE_TEXT + i as isize + if *kind == Say::Hint { 1000 } else { 0 });
        font(c, f);
        let _ = MoveWindow(c, x, y, width - pad - x, tr.bottom, false);
        if i == 0 {
            let c = mk(d, "STATIC", icon, 0x80, 0, 0, 10, 10, CHOICE_ICON);
            font(c, ui_font(18, 400, "Segoe MDL2 Assets"));
            let _ = MoveWindow(c, pad, y + sc(2), sc(24), sc(22), false);
        }
        y += tr.bottom + sc(if i == 0 { 10 } else { 6 });
    }
    // the buttons, from the right; the Tab key goes from left to right
    y += sc(14);
    let old = SelectObject(dc, HGDIOBJ(ui_font(13, 600, "Segoe UI").0));
    let bw: Vec<i32> = buttons.iter().map(|b| text_sz(dc, b).cx + sc(if *b == OPEN_LOG { 48 } else { 28 })).collect();
    SelectObject(dc, old);
    ReleaseDC(Some(d), dc);
    let mut x = width - pad - bw.iter().sum::<i32>() - sc(8) * (buttons.len() as i32 - 1);
    let last = buttons.len() - 1;
    for (i, b) in buttons.iter().enumerate() {
        let id = if i == last { CHOICE_MAIN } else { CHOICE_BTN + i as isize };
        let c = mk(d, "BUTTON", b, WS_TABSTOP.0 | (i == last) as u32, 0, 0, 10, 10, id);
        let _ = MoveWindow(c, x, y, bw[i], sc(32), false);
        x += bw[i] + sc(8);
    }
    skin_children(d);
    size_box(d, width, y + sc(32) + sc(20));
    match run_box(owner, d, CHOICE_MAIN, |b| b).unwrap_or(-1) { -1 => closed, CHOICE_MAIN => last, b => (b - CHOICE_BTN) as usize }
}
// a yes or no question: a title, what will happen, and the red button that does it
unsafe fn ask(owner: HWND, icon: &str, title: String, text: &str, hint: &str, no: &str, yes: &str) -> bool {
    let mut says = vec![(Say::Title, title)];
    for (k, t) in [(Say::Text, text), (Say::Hint, hint)] { if !t.is_empty() { says.push((k, t.to_string())); } }
    choice_dialog(owner, icon, &says, &[no, yes], 0) == 1
}

const OPEN_LOG: &str = "Open log";
unsafe fn open_last_log() {
    // file names carry the date, so the last one in order is the newest
    let last = std::fs::read_dir(log_dir()).ok().and_then(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "log")).max());
    if let Some(f) = last { let _ = std::process::Command::new(sys_exe("notepad.exe")).arg(f).spawn(); }
}

// a connection that did not work. `live`: it had signed in before
struct Fail { server: String, user: String, gw: String, live: bool, msg: String }

// a failure in plain words: what happened, and what to check
fn fail_text(f: &Fail) -> (String, &'static str) {
    const NAME: &str = "Check the name, and that your VPN or private access is connected.";
    const OFF: &str = "The computer may be off, or a firewall blocks it.";
    const GW: &str = "Check the gateway's name, your sign-in and the access token.";
    const LOG: &str = "Try again. If it keeps happening, open the log for details.";
    const LOST: &str = "Check the network, then try again.";
    let (host, port) = split_port(&f.server);
    let msg = f.msg.as_str();
    if msg.starts_with("Host name not found") { return (format!("Computer \"{host}\" was not found."), NAME); }
    if msg.starts_with("Cannot reach host") {
        let port = port.unwrap_or(3389);
        // the number is the same in every Windows language
        if msg.contains("os error 10061") { return (format!("Computer \"{host}\" refused the connection on port {port}."), "Remote Desktop may be turned off, or the port is wrong."); }
        return (format!("Computer \"{host}\" did not answer on port {port}."), OFF);
    }
    if msg.starts_with("No response") {
        return (format!("Computer \"{host}\" did not start a session within {} seconds.", CONNECT_TIMEOUT_MS / 1000), "Its port is open. Check Network Level Authentication and its certificate.");
    }
    if let Some(n) = msg.strip_prefix("Fatal error: ") { return (format!("The Remote Desktop control stopped with error {n}."), LOG); }
    let Some(why) = msg.strip_prefix("Disconnected: ") else { return (sentence(msg), LOG) };
    // the code is the number at the end, in brackets
    let code: i32 = why.rsplit('(').next().unwrap_or("").chars().filter(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap_or(0);
    match code {
        260 => (format!("Computer \"{host}\" was not found."), NAME),
        264 | 516 | 1796 if !f.live => (format!("Computer \"{host}\" did not answer (code {code})."), OFF),
        2055 | 2567 => (format!("The user name or password was not accepted (code {code})."), "Check the user name, domain and password."),
        50331649 | 50331669 => (format!("The gateway did not accept the sign-in (code {code})."), GW),
        50331660 => (format!("Gateway \"{}\" was not found or did not answer.", f.gw), NAME),
        // about the account: trying again does not help, and can lock it for longer
        2823 | 3079 | 3335 | 3591 | 3847 | 4103 | 4359 | 4615 | 4871 | 50331681 => (sentence(why), "Ask the administrator of this account."),
        c if c >= 50331648 => (sentence(why), GW),
        _ if why.starts_with("code ") => (format!("The connection ended with {why}."), LOG),
        _ => (sentence(why), if f.live { LOST } else { LOG }),
    }
}
// starts with a capital letter and ends with a full stop
fn sentence(s: &str) -> String {
    let s = s.trim();
    let mut c = s.chars();
    let t = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
    if t.ends_with(['.', '!', '?']) { t } else { t + "." }
}

// two devices can share a computer name with different users: a device is identified by both
fn same_device(d: &Device, server: &str, user: &str) -> bool {
    d.name.eq_ignore_ascii_case(server) && d.user.eq_ignore_ascii_case(user)
}

// one box for all failures that arrive together; each line names the computer and user
unsafe fn show_failures(h: HWND) {
    let fails: Vec<Fail> = FAILS.with(|f| std::mem::take(&mut *f.borrow_mut()));
    if fails.is_empty() { return; }
    show_main(h);
    let mut says = vec![];
    if let [f] = &fails[..] {
        let (what, hint) = fail_text(f);
        says.push((Say::Title, if f.live { format!("Connection to {} was lost", f.server) } else { format!("Can't connect to {}", f.server) }));
        says.push((Say::Text, what));
        says.push((Say::Hint, hint.into()));
    } else {
        says.push((Say::Title, format!("{} connections failed", fails.len())));
        for (i, f) in fails.iter().enumerate() {
            let (what, hint) = fail_text(f);
            if i > 0 { says.push((Say::Gap, String::new())); }
            says.push((Say::Text, if f.user.is_empty() { f.server.clone() } else { format!("{} ({})", f.server, f.user) }));
            says.push((Say::Hint, format!("{what} {hint}")));
        }
    }
    if choice_dialog(h, "\u{E783}", &says, &[OPEN_LOG, "Try again", "Close"], 2) == 1 {
        for f in &fails { retry_device(h, &f.server, &f.user); }
    }
}

// connect again to a saved device with its saved settings; a typed-in connection uses the form as it is
unsafe fn retry_device(h: HWND, server: &str, user: &str) {
    let dev = ST.with(|s| s.borrow().devices.iter().find(|d| same_device(d, server, user)).cloned());
    match dev {
        Some(d) => connect_device(h, &d),
        // from Quick Connect: what was typed is still there, unless it was changed meanwhile
        None if FORM_PAGE.with(|f| f.get()) == PAGE_QUICK && text(h, ID_SERVER).trim().eq_ignore_ascii_case(server) => connect(h),
        None => set_view(h, 0),
    }
}
// connects a saved device; what is on Quick Connect stays as it is
unsafe fn connect_device(h: HWND, d: &Device) {
    lend_form(h, || { apply_device(h, d); connect(h); });
}

// a connection that did not work: close it and queue the message; failures that arrive together share one box
unsafe fn connect_failed(h: HWND, id: u32, msg: String) {
    let Some((server, user, gw, live)) = ST.with(|s| s.borrow().sessions.iter().find(|x| x.id == id).map(|x| (x.server.clone(), x.user.clone(), x.gw.clone(), x.live))) else { return };
    disconnect(h, id);
    log_line(&format!("#{id} failed: {server} as '{user}': {msg}"));
    FAILS.with(|f| f.borrow_mut().push(Fail { server, user, gw, live, msg }));
    SetTimer(Some(h), TIMER_FAILS, 1200, None);
}

// the gateway settings as text for the log; never the token or a password
fn gateway_text(g: &GwCfg) -> String {
    if g.mode == 0 { return "gateway found automatically".into(); }
    if g.mode != 1 { return "no gateway".into(); }
    let tok = if g.logon == 3 { format!(" ({} characters)", g.token.trim().chars().count()) } else { String::new() };
    format!("gateway {} using '{}'{tok}{}", g.host.trim(), GW_LOGON[g.logon.clamp(0, 5) as usize], if g.bypass { ", bypass for local" } else { "" })
}
// why a computer or gateway name cannot be used; None when it looks fine
fn bad_name(what: &str, name: &str) -> Option<String> {
    if name.contains("://") { return Some(format!("The {what} name \"{name}\" is a web address: enter only the name, without https://")); }
    let c = name.chars().find(|c| c.is_whitespace() || "()/\\\"'<>|,;?*@&=+#!".contains(*c))?;
    Some(format!("The {what} name \"{name}\" cannot contain {}", if c.is_whitespace() { "a space".to_string() } else { format!("\"{c}\"") }))
}

unsafe fn connect(h: HWND) {
    set_status(h, ""); // an earlier message is out of date now
    quick_cred(h);
    let server = text(h, ID_SERVER).trim().to_string();
    if server.is_empty() { set_status(h, "Enter computer name"); return; }
    let (host, port) = split_port(&server);
    sync_gw(h);
    let gw = ST.with(|s| s.borrow().gw.clone());
    let user_now = form_cred(h).map(|c| c.user).unwrap_or_default();
    let admin = admin_mode(h);
    let id = ST.with(|s| { let mut s = s.borrow_mut(); s.next_id += 1; s.next_id });
    log_line(&format!("#{id} connect {server} as '{user_now}', {}, display {}{}{}", gateway_text(&gw),
        match slider(h) as usize { i if i >= 8 => "full screen".to_string(), i => format!("{}x{}", RES[i].0, RES[i].1) },
        if checked(h, ID_MON) { " on all monitors" } else { "" }, if admin { ", admin mode" } else { "" }));
    if let Some(m) = bad_name("computer", &server) { set_error(h, &m); return; }
    if gw.mode == 1 { if let Some(m) = bad_name("gateway", gw.host.trim()) { set_error(h, &m); return; } }
    remember(h, &server, &user_now, if gw.mode == 1 { gw.host.trim() } else { "" }, false);
    if gw.mode == 1 && gw.host.trim().is_empty() { set_error(h, "Enter the gateway server name"); return; }
    if gw.mode == 1 && gw.logon == 3 && gw.token.trim().is_empty() { set_error(h, "Enter the gateway access token"); return; }
    if gw.mode == 1 && (gw.logon == 4 || gw.logon == 5) {
        let (gh, gu, gp) = GW_CRED.with(|c| c.borrow().clone());
        if !gu.is_empty() && gh.eq_ignore_ascii_case(gw.host.trim()) { save_cred(gw.host.trim(), &gu, &gp); }
    }
    persist(h);
    let i = slider(h) as usize;
    let full = i >= 8;
    let multimon = checked(h, ID_MON);
    let real = RealPixels::on(); // until the session window and the control in it exist
    let (dw, dh) = if full { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) } else { RES[i] };

    // session window
    let hi = GetModuleHandleW(None).unwrap();
    let mut rc = RECT { left: 0, top: 0, right: dw, bottom: dh };
    let _ = AdjustWindowRect(&mut rc, WS_OVERLAPPEDWINDOW, false);
    let title = format!("{} - rusty-mstsc", server);
    let sess = CreateWindowExW(WINDOW_EX_STYLE(0), w!("RmSession"), &HSTRING::from(title),
        WS_OVERLAPPEDWINDOW, CW_USEDEFAULT, CW_USEDEFAULT, rc.right - rc.left, rc.bottom - rc.top,
        None, None, Some(hi.into()), None).unwrap();
    let sdpi = window_dpi(sess);
    if !full {
        // the frame is thicker on a monitor with more scaling: correct the size for the frame it really has
        let (mut o, mut c) = (RECT::default(), RECT::default());
        if GetWindowRect(sess, &mut o).is_ok() && GetClientRect(sess, &mut c).is_ok() {
            let (fw, fh) = (o.right - o.left - c.right, o.bottom - o.top - c.bottom);
            let _ = SetWindowPos(sess, None, 0, 0, dw + fw, dh + fh, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
    let Some((_hw, rdp)) = make_host(sess) else {
        let _ = DestroyWindow(sess);
        set_error(h, "mstscax/atl not available");
        return;
    };
    // start at exactly the size that will be on the screen, so that the first picture is sharp. Windows makes a window
    // that is too big for the screen smaller, and full screen can be on a monitor other than the main one
    let (dw, dh) = if multimon && full { (dw, dh) } else {
        let mut rc = RECT::default();
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if full && GetMonitorInfoW(MonitorFromWindow(sess, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() { rc = mi.rcMonitor; }
        else { let _ = GetClientRect(sess, &mut rc); }
        session_size(rc)
    };
    drop(real);
    let (user, pass) = form_cred(h).map(|c| (c.user, c.pass)).unwrap_or_default();
    let mut failed: Vec<&'static str> = vec![];

    rdp.set("Server", BSTR::from(host.as_str()), &mut failed);
    if !user.is_empty() { rdp.set("UserName", BSTR::from(user.as_str()), &mut failed); }
    rdp.set("DesktopWidth", dw, &mut failed);
    rdp.set("DesktopHeight", dh, &mut failed);
    if !rdp.set_scale(session_scale(sdpi)) { failed.push("text scaling"); }
    log_line(&format!("#{id} starts at {dw}x{dh}, {} %", session_scale(sdpi)));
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
        // full screen happens in this app's own window; otherwise the control opens a second window with the mstsc icon
        a.set("ContainerHandledFullScreen", 1i32, &mut failed);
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
                // with an access token the gateway is always used
                t.set("GatewayUsageMethod", if gw.bypass && gw.logon != 3 { 2i32 } else { 1i32 }, &mut failed);
                t.set("GatewayProfileUsageMethod", 1i32, &mut failed);
                t.set("GatewayHostname", BSTR::from(gw.host.trim()), &mut failed);
            }
            t.set("GatewayCredsSource", CREDSRC[credsrc_idx(gw.logon)], &mut failed);
            if gw.share && gw.logon != 3 { t.set("GatewayCredSharing", 1i32, &mut failed); }
            if gw.mode == 1 && gw.logon == 3 {
                let mut bad = vec![];
                match gateway_cookie(gw.token.trim()) {
                    Some(c) => {
                        // the size is the length of the base64 text
                        t.set("GatewayEncryptedAuthCookie", BSTR::from(c.as_str()), &mut bad);
                        t.set("GatewayEncryptedAuthCookieSize", c.len() as i32, &mut bad);
                    }
                    None => bad.push("token encryption"),
                }
                // without the token the gateway would only refuse the connection: stop here and say why
                if !bad.is_empty() {
                    let _ = DestroyWindow(sess);
                    let m = format!("The gateway access token could not be set: {}", bad.join(", "));
                    log_line(&m);
                    set_status(h, &m);
                    return;
                }
            }
        } else {
            let _ = DestroyWindow(sess);
            set_error(h, "RD Gateway not supported by this control");
            return;
        }
    }
    // event sink
    let mut cp_out = None;
    let mut cookie = 0u32;
    let sink: IMsTscAxEvents = Sink { hwnd: h.0 as isize, sid: id }.into();
    let advised = (|| -> std::result::Result<(IConnectionPoint, u32), String> {
        let step = |what: &str, e: windows::core::Error| format!("{what}, 0x{:08X}", e.code().0);
        let cpc = rdp.0.cast::<IConnectionPointContainer>().map_err(|e| step("no event container", e))?;
        let cp = cpc.FindConnectionPoint(&IMsTscAxEvents::IID).map_err(|e| step("no event source", e))?;
        let unk: IUnknown = sink.cast().map_err(|e| step("bad event sink", e))?;
        let c = cp.Advise(&unk).map_err(|e| step("subscribe refused", e))?;
        Ok((cp, c))
    })();
    let mut why = String::new();
    match advised {
        Ok((cp, c)) => { cookie = c; cp_out = Some(cp); }
        Err(e) => why = e,
    }
    // without the event connection the app would never learn of a failed connection: refuse to connect
    let sink_ok = cp_out.is_some();
    if !sink_ok {
        ST.with(|s| s.borrow_mut().sessions.push(Session { id, win: sess, rdp: rdp.clone(), cp: cp_out, cookie,
            server: server.clone(), user: user.clone(), via_gw: gw.mode == 1, dynres: !multimon, dpi: sdpi, last: (0, 0), retries: 0, full, multimon, before_full: None, live: false, gw: if gw.mode == 1 { gw.host.trim().to_string() } else { String::new() } }));
        connect_failed(h, id, format!("Cannot receive events from the RDP control ({why}); not connecting"));
        return;
    }
    ST.with(|s| s.borrow_mut().sessions.push(Session { id, win: sess, rdp: rdp.clone(), cp: cp_out, cookie,
        server: server.clone(), user: user.clone(), via_gw: gw.mode == 1, dynres: !multimon, dpi: sdpi, last: (0, 0), retries: 0, full, multimon, before_full: None, live: false, gw: if gw.mode == 1 { gw.host.trim().to_string() } else { String::new() } }));
    update_cred_btns(h);
    if !failed.is_empty() { log_line(&format!("#{id} {server}: settings not applied: {}", failed.join(", "))); }
    // Through a gateway the control reports its own errors. A test of our own would be wrong there: a private access
    // client (ZTSA) can take longer to open the way. The window stays hidden until there is something to see, unless
    // the control may have to ask for a user name or password
    if gw.mode == 1 {
        let gw_ready = gw.logon == 3 || (gw.logon >= 4 && GW_CRED.with(|c| { let c = c.borrow(); !c.1.is_empty() && !c.2.is_empty() }));
        start_session(h, id, gw_ready && !user.is_empty() && !pass.is_empty());
        return;
    }
    // directly: the computer must answer first, so that no window opens for one that cannot be reached
    show_waiting(h);
    let main = h.0 as isize;
    let port = port.unwrap_or(3389);
    std::thread::spawn(move || {
        let m = match reach_check(&host, port) {
            Ok(()) => WM_CONNECT_GO,
            Err(e) => { CONN_ERR.lock().unwrap().push((id, e)); WM_CONNECT_FAIL }
        };
        unsafe { let _ = PostMessageW(Some(HWND(main as *mut c_void)), m, WPARAM(id as usize), LPARAM(0)); }
    });
}

// tells the control to connect; `hidden`: its window opens later, see on_event
unsafe fn start_session(h: HWND, id: u32, hidden: bool) {
    let Some((win, rdp, via_gw)) = ST.with(|s| s.borrow().sessions.iter().find(|x| x.id == id).map(|x| (x.win, x.rdp.clone(), x.via_gw))) else { return };
    if let Err(e) = rdp.call("Connect") {
        connect_failed(h, id, format!("Connect failed: {}", err_text(&e)));
        return;
    }
    if hidden { SetTimer(Some(win), TIMER_REVEAL, REVEAL_MS, None); } else { reveal(win); }
    show_waiting(h);
    SetTimer(Some(h), TIMER_NET, 5000, None);
    // not through a gateway: typing a password when the control asks for one can take longer than this
    if !via_gw { SetTimer(Some(win), TIMER_CONNECT, CONNECT_TIMEOUT_MS, None); }
}

// opens a session window that is still hidden, and gives it the focus
unsafe fn reveal(win: HWND) {
    let _ = KillTimer(Some(win), TIMER_REVEAL);
    if IsWindowVisible(win).as_bool() { return; }
    let Some((full, main)) = ST.with(|s| { let s = s.borrow(); s.sessions.iter().find(|x| x.win == win).map(|x| (x.full, s.main)) }) else { return };
    let _ = ShowWindow(win, if full { SW_SHOWMAXIMIZED } else { SW_SHOW });
    if full { set_full(win, true); } // at once: a framed window would shrink the picture until the sign-in is done
    // a question the control is asking (certificate, password) keeps the focus
    let _ = SetForegroundWindow(GetLastActivePopup(win));
    show_waiting(main);
}

// the bottom line names the computers whose window is not open yet, and is empty when there are none
unsafe fn show_waiting(h: HWND) {
    let list: Vec<(HWND, String)> = ST.with(|s| s.borrow().sessions.iter().map(|x| (x.win, x.server.clone())).collect());
    let names: Vec<String> = list.into_iter().filter(|x| !IsWindowVisible(x.0).as_bool()).map(|x| x.1).collect();
    if !names.is_empty() { set_text(h, ID_STATUS, &format!("Connecting to {}...", names.join(", "))); }
    else if text(h, ID_STATUS).starts_with("Connecting to ") { set_text(h, ID_STATUS, ""); }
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
    if drawer_open() { save_connection(h, false); return; }
    match cur_view() {
        0 => connect(h),
        1 | 2 => { if selected_rows(h).len() > 1 { batch_connect(h); } else { list_connect(h); } }
        3 | 4 => saved_edit(h), // credentials / gateways: Enter edits the selected one
        _ => {}
    }
}

// connect to the selected device: its saved settings fill the form, then the normal connect runs
unsafe fn list_connect(h: HWND) {
    let Some(i) = selected_device(h) else { set_status(h, "Select a device first"); return };
    let d = ST.with(|s| s.borrow().devices[i].clone());
    connect_device(h, &d);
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
    let title = ST.with(|s| device_title(&s.borrow().devices[i]));
    if !ask(h, "\u{E74D}", format!("Delete {title}?"), "It is removed from the device list.", "Saved passwords are kept.", "Cancel", "Delete") { return; }
    ST.with(|s| {
        let mut s = s.borrow_mut();
        s.devices.remove(i);
        s.hist.retain(|x| !x.server.eq_ignore_ascii_case(&name));
    });
    cfg_save();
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
    for d in devs {
        if !device_has_pw(&d) { skipped.push(d.name.clone()); continue; }
        connect_device(h, &d);
    }
    if !skipped.is_empty() { set_error(h, &format!("Needs a password, connect these one at a time: {}", skipped.join(", "))); }
}

// removes the selected devices after a confirmation; saved passwords are kept
unsafe fn batch_delete(h: HWND) {
    let mut idx = selected_devices(h);
    let n = idx.len();
    if n == 0 { return; }
    if !ask(h, "\u{E74D}", if n == 1 { "Delete 1 device?".into() } else { format!("Delete {n} devices?") }, "Their saved settings are removed.", "Saved passwords are kept.", "Cancel", "Delete") { return; }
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
fn cur_view() -> u8 { ST.with(|s| s.borrow().view) }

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
    // a user name without a saved credential is shown as typed in, so that saving keeps it
    if d.cred != CRED_INLINE && cred.is_none() && !d.user.is_empty() && FORM_CRED.with(|x| x.get()) == 0 {
        FORM_CRED.with(|x| x.set(CRED_INLINE));
        set_text(h, ID_UPWD_USER, &d.user);
    }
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
    // typed in with the device; without one, Windows may still have a password stored for this computer
    if d.cred == CRED_INLINE && d.cri.split_once(',').is_some_and(|(_, p)| !dpapi_unhex(p).unwrap_or_default().is_empty()) {
        return true;
    }
    if let (Some(c), _) = linked(d) { return !c.pass.is_empty(); }
    matches!(read_cred(&d.name), Some((u, Some(_))) if user_matches(&d.user, &u))
}

// ---- the credential and gateway box: a label above each field, Cancel and Save ----
#[derive(Clone)]
enum Kind { Text(String), Secret(String), Choice(Vec<String>, usize), Check(bool) }
#[derive(Clone)]
struct Field { label: String, kind: Kind, when: Option<(usize, usize)> } // shown only when field j's choice is `want`
thread_local! {
    static FORM_FIELDS: RefCell<Vec<Field>> = RefCell::new(vec![]);
    static FORM_FRAMES: RefCell<Vec<(RECT, isize)>> = RefCell::new(vec![]); // the painted frames of the text boxes
    static FORM_REQUIRED: RefCell<Vec<usize>> = RefCell::new(vec![]);
}

// returns the field values as text (choices as their index, checkboxes as 1/0), or None on Cancel
unsafe fn form_dialog(main: HWND, title: &str, fields: Vec<Field>, required: &[usize]) -> Option<Vec<String>> {
    let hi = GetModuleHandleW(None).unwrap();
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(form_proc), hInstance: hi.into(), lpszClassName: w!("RmForm"),
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap(), ..Default::default() }); // 2nd call fails harmlessly
    let d = CreateWindowExW(WS_EX_CONTROLPARENT, w!("RmForm"), &HSTRING::from(title), WS_POPUP | WS_CLIPCHILDREN,
        0, 0, sc(CHOICE_W), 10, Some(main), None, Some(hi.into()), None).unwrap();
    let t = WS_TABSTOP.0;
    let font = |c: HWND, px: i32, weight: i32| { SendMessageW(c, WM_SETFONT, Some(WPARAM(ui_font(px, weight, "Segoe UI").0 as usize)), Some(LPARAM(0))); };
    font(mk(d, "STATIC", title, 0x80, 22, 20, CHOICE_W - 44, 24, FORM_TITLE), 16, 600);
    for (i, f) in fields.iter().enumerate() {
        let id = FORM_ID + i as isize;
        if !matches!(f.kind, Kind::Check(_)) { font(mk(d, "STATIC", &f.label, 0x80, 0, 0, 10, 18, LBL_BASE + i as isize), 12, 400); }
        let c = match &f.kind {
            // "Edit" without a border of its own: the box paints the frame
            Kind::Text(v) => mk(d, "Edit", v, 0x80 | t, 0, 0, 10, 18, id),
            Kind::Secret(v) => mk(d, "Edit", v, 0x80 | 0x20 | t, 0, 0, 10, 18, id),
            Kind::Choice(items, sel) => {
                let c = mk(d, "COMBOBOX", "", 3 | WS_VSCROLL.0 | t, 0, 0, 10, 260, id);
                let refs: Vec<&str> = items.iter().map(|s| s.as_str()).collect();
                combo_fill(c, &refs, *sel);
                c
            }
            Kind::Check(on) => {
                let c = mk(d, "BUTTON", &f.label, 3 | t, 0, 0, 10, 20, id);
                SendMessageW(c, BM_SETCHECK, Some(WPARAM(*on as usize)), None);
                c
            }
        };
        font(c, 13, 400);
        if class_is(c, "combobox") { SendMessageW(c, CB_SETITEMHEIGHT, Some(WPARAM(usize::MAX)), Some(LPARAM(sc(26) as isize))); }
    }
    font(mk(d, "STATIC", "", 0x80, 0, 0, 10, 18, FORM_NOTE), 13, 400);
    mk(d, "BUTTON", "Cancel", t, 0, 0, 10, 32, 2);
    mk(d, "BUTTON", "Save", 1 | t, 0, 0, 10, 32, 1);
    skin_children(d);

    FORM_FIELDS.with(|f| *f.borrow_mut() = fields);
    FORM_REQUIRED.with(|r| *r.borrow_mut() = required.to_vec());
    form_relayout(d);
    run_box(main, d, FORM_ID, |b| (b == 1).then(|| form_values(d))).flatten()
}
// stacks the visible fields, hides the others, and resizes the box to fit
unsafe fn form_relayout(d: HWND) {
    let fields = FORM_FIELDS.with(|f| f.borrow().clone());
    let (x, w) = (22, CHOICE_W - 44);
    let mut y = 58;
    let mut frames = vec![];
    let place = |c: HWND, x: i32, y: i32, w: i32, h: i32| { let _ = MoveWindow(c, sc(x), sc(y), sc(w), sc(h), true); };
    for (i, f) in fields.iter().enumerate() {
        let on = match f.when {
            Some((j, want)) => SendMessageW(dget(d, FORM_ID + j as isize), CB_GETCURSEL, None, None).0 as usize == want,
            None => true,
        };
        let (id, lbl) = (FORM_ID + i as isize, dget(d, LBL_BASE + i as isize));
        let c = dget(d, id);
        for k in [lbl, c] { let _ = ShowWindow(k, if on { SW_SHOW } else { SW_HIDE }); }
        if !on { continue; }
        if let Kind::Check(_) = f.kind { place(c, x, y, w, 22); y += 30; continue; }
        place(lbl, x, y, w, 18);
        if let Kind::Choice(..) = f.kind { place(c, x, y + 19, w, 260); }
        else {
            place(c, x + 10, y + 26, w - 20, 18);
            frames.push((RECT { left: sc(x), top: sc(y + 19), right: sc(x + w), bottom: sc(y + 51) }, id));
        }
        y += 61;
    }
    FORM_FRAMES.with(|f| *f.borrow_mut() = frames);
    y += 6;
    place(dget(d, 1), x + w - 72, y, 72, 32);
    place(dget(d, 2), x + w - 72 - 8 - 78, y, 78, 32);
    place(dget(d, FORM_NOTE), x, y + 7, w - 72 - 8 - 78 - 10, 18);
    size_box(d, sc(CHOICE_W), sc(y + 32 + 20));
    place_box(); // keeps it in the middle; does nothing before the box is shown
    let _ = InvalidateRect(Some(d), None, true);
}

unsafe extern "system" fn form_proc(d: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_COMMAND => {
            let (id, note) = ((w.0 & 0xffff) as isize, (w.0 >> 16) as u32 & 0xffff);
            if id >= FORM_ID {
                match note {
                    // a list has a new choice: show or hide the fields that depend on it
                    1 => form_relayout(d),
                    // a text box got or lost the focus: its frame changes colour
                    0x100 | 0x200 => {
                        let r = FORM_FRAMES.with(|f| f.borrow().iter().find(|f| f.1 == id).map(|f| f.0));
                        if let Some(r) = r { let _ = InvalidateRect(Some(d), Some(&r), true); }
                    }
                    0x300 if !window_text(dget(d, FORM_NOTE)).is_empty() => { let _ = SetWindowTextW(dget(d, FORM_NOTE), w!("")); }
                    _ => {}
                }
                return LRESULT(0);
            }
            match id {
                1 => {
                    // a required field left empty: say so and keep the box open
                    let required = FORM_REQUIRED.with(|r| r.borrow().clone());
                    let missing = required.into_iter().find(|&i| dtext(d, FORM_ID + i as isize).trim().is_empty());
                    if let Some(i) = missing {
                        let label = FORM_FIELDS.with(|f| f.borrow()[i].label.clone());
                        let _ = SetWindowTextW(dget(d, FORM_NOTE), &HSTRING::from(format!("{label} is required")));
                        let _ = SetFocus(Some(dget(d, FORM_ID + i as isize)));
                        return LRESULT(0);
                    }
                    end_box(d, 1);
                }
                2 => end_box(d, 2),
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => { end_box(d, 2); LRESULT(0) }
        WM_ERASEBKGND => {
            let dc = HDC(w.0 as *mut c_void);
            paint_box(d, dc);
            for (r, id) in FORM_FRAMES.with(|f| f.borrow().clone()) { paint_field(dc, r, dget(d, id)); }
            LRESULT(1)
        }
        // a click on the frame around a text box goes to the text box
        WM_LBUTTONDOWN => {
            let (x, y) = ((l.0 & 0xffff) as i16 as i32, ((l.0 >> 16) & 0xffff) as i16 as i32);
            let hit = FORM_FRAMES.with(|f| f.borrow().iter().find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom).map(|f| f.1));
            if let Some(id) = hit { let _ = SetFocus(Some(dget(d, id))); }
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let (p, dc) = (pal(), HDC(w.0 as *mut c_void));
            let id = GetDlgCtrlID(HWND(l.0 as *mut c_void)) as isize;
            SetTextColor(dc, if id == FORM_NOTE { p.nav_active_text } else if (LBL_BASE..FORM_TITLE).contains(&id) { p.muted } else { p.text });
            SetBkColor(dc, p.surface);
            LRESULT(static_brush(p.surface).0 as isize)
        }
        _ => DefWindowProcW(d, m, w, l),
    }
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
        if !ask(h, "\u{E74D}", format!("Delete the credential {name}?"), "Devices that use it will have no credential.", "", "Cancel", "Delete") { return; }
        ST.with(|s| {
            let mut s = s.borrow_mut();
            s.creds.remove(i);
            for d in s.devices.iter_mut() { if d.cred == id { d.cred = 0; } }
        });
    } else {
        let (id, name) = ST.with(|s| { let s = s.borrow(); (s.gws[i].id, s.gws[i].name.clone()) });
        if !ask(h, "\u{E74D}", format!("Delete the gateway {name}?"), "Devices that use it will connect without a gateway.", "", "Cancel", "Delete") { return; }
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
    show_waiting(h);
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
        if !ask(win, "\u{E7E8}", format!("Disconnect from {server}?"), "Programs keep running on the remote computer.", "", "Cancel", "Disconnect") { return; }
    }
    log_line(&format!("#{id} {server}: closed by the user"));
    disconnect(h, id);
}
// true = OK to close the application
unsafe fn confirm_exit(h: HWND, update: bool) -> bool {
    let n = ST.with(|s| s.borrow().sessions.len());
    if n == 0 { return true; }
    show_main(h); // box must be visible even if launcher is minimized
    let (title, yes) = if update { ("Restart rusty-mstsc to update?", "Disconnect and restart") } else { ("Close rusty-mstsc?", "Disconnect and close") };
    let text = if n == 1 { "1 session is open. It will be disconnected.".to_string() } else { format!("{n} sessions are open. They will be disconnected.") };
    ask(h, "\u{E7E8}", title.into(), &text, "Programs keep running on the remote computers.", "Cancel", yes)
}

// a session signed in: its device's "last connected" time becomes now
unsafe fn mark_connected(h: HWND, sid: u32) {
    let hit = ST.with(|s| {
        let mut s = s.borrow_mut();
        let Some((server, user)) = s.sessions.iter().find(|x| x.id == sid).map(|x| (x.server.clone(), x.user.clone())) else { return false };
        let mut hit = false;
        for d in s.devices.iter_mut().filter(|d| same_device(d, &server, &user) || (d.user.is_empty() && d.name.eq_ignore_ascii_case(&server))) {
            d.last = now_secs();
            hit = true;
        }
        hit
    });
    if hit {
        cfg_save();
        if matches!(cur_view(), 1 | 2) { refresh_list(h); }
    }
}

unsafe fn on_event(h: HWND, sid: u32, ev: i32, arg: i32) {
    let Some((win, server)) = ST.with(|s| s.borrow().sessions.iter().find(|x| x.id == sid).map(|x| (x.win, x.server.clone()))) else { return };
    // connected, signed in, or a certificate question: time to show the window
    if matches!(ev, 2 | 3 | 18) { reveal(win); }
    match ev {
        // connected, still signing in
        2 => log_line(&format!("#{sid} connected to {server}, signing in")),
        // 3 LoginComplete, 5 EnterFullScreen, 6 LeaveFullScreen
        3 | 5 | 6 => {
            if ev == 3 {
                log_line(&format!("#{sid} logged in to {server}"));
                let full = ST.with(|s| s.borrow().sessions.iter().find(|x| x.id == sid).filter(|x| x.full).map(|x| x.rdp.clone()));
                if let Some(rdp) = full {
                    set_full(win, true);
                    if rdp.get_i32("FullScreen") == 0 { rdp.set("FullScreen", true, &mut vec![]); }
                }
                ST.with(|s| if let Some(x) = s.borrow_mut().sessions.iter_mut().find(|x| x.id == sid) { x.live = true; });
                mark_connected(h, sid);
            }
            SetTimer(Some(win), TIMER_RESIZE, 600, None);
        }
        4 | 10 => {
            let msg = if ev == 4 { format!("Disconnected: {}", reason_text(arg)) } else { format!("Fatal error: {arg}") };
            let rdp = ST.with(|s| s.borrow().sessions.iter().find(|x| x.id == sid).map(|x| x.rdp.clone()));
            let (ext, says) = rdp.map(|r| { let ext = r.get_i32("ExtendedDisconnectReason"); (ext, r.error_text(arg, ext)) }).unwrap_or_default();
            // signed out or disconnected on purpose, inside the session or by an administrator: not an error,
            // whatever number the control gives
            let normal = ev == 4 && (arg <= 3 || matches!(ext, 1 | 2 | 11 | 12));
            if normal {
                // an ordinary end of a session: Windows only has "an internal error has occurred" for these, which is not true
                log_line(&format!("#{sid} {server}: session ended: {}{}", reason_text(arg), ext_text(ext)));
            } else {
                log_line(&format!("#{sid} {server}: {msg}{}{}", ext_text(ext), if says.is_empty() { String::new() } else { format!("; Windows says: {says}") }));
            }
            // a code without a text of its own here: show Windows' explanation
            let msg = if ev == 4 && reason_text(arg) == format!("code {arg}") && !says.is_empty() { format!("Disconnected: {} (code {arg})", says.trim_end_matches('.')) } else { msg };
            if !normal {
                connect_failed(h, sid, msg); // closes the session and offers Retry
            } else {
                disconnect(h, sid);
            }
        }
        // the connection bar or Ctrl+Alt+Break: this window does the full screen part itself
        // while the window is still hidden this waits for the sign-in (3), which does the same
        8 => if IsWindowVisible(win).as_bool() { set_full(win, true) },
        9 => set_full(win, false),
        14 => { let _ = ShowWindow(win, SW_MINIMIZE); }
        15 => close_session(h, win),
        11 => log_line(&format!("#{sid} {server}: warning {arg} from the RDP control")),
        17 => log_line(&format!("#{sid} {server}: connection lost, reconnecting")),
        _ => {}
    }
}

// ================= command line: [file.rdp] [/v:host[:port]] [/f] [/admin] =================
unsafe fn apply_cli(h: HWND) {
    apply_args(h, std::env::args().skip(1).collect());
}
// arguments: [file.rdp] [/v:host[:port]] [/f] [/admin]; also used when a second launch hands over its arguments
// a .rdp file can come from anywhere (mail, a web page): show where it goes and what it shares, then connect if wanted
unsafe fn ask_file(h: HWND) {
    let gw = ST.with(|s| s.borrow().gw.clone());
    let user = form_cred(h).map(|c| c.user).unwrap_or_default();
    let shares: Vec<&str> = [(ID_DRIVES, "drives"), (ID_CLIP, "clipboard"), (ID_PRINT, "printers"), (ID_SMART, "smart cards"), (ID_MIC, "microphone"), (ID_WEBAUTHN, "Windows Hello and security keys")]
        .iter().filter(|(id, _)| checked(h, *id)).map(|(_, n)| *n).collect();
    let mut says = vec![(Say::Title, "Open this .rdp file?".to_string()), (Say::Text, format!("Computer: {}", text(h, ID_SERVER).trim()))];
    if gw.mode == 1 { says.push((Say::Text, format!("Gateway: {}", gw.host.trim()))); }
    if !user.is_empty() { says.push((Say::Text, format!("User: {user}"))); }
    if !shares.is_empty() { says.push((Say::Text, format!("Shared with that computer: {}", shares.join(", ")))); }
    says.push((Say::Hint, "Connect only if you trust where this file came from.".into()));
    if choice_dialog(h, "\u{E7BA}", &says, &["Cancel", "Connect"], 0) == 1 { connect(h); } else { log_line("opening a .rdp file was cancelled"); }
}

unsafe fn apply_args(h: HWND, args: Vec<String>) {
    let (mut file, mut server, mut full, mut admin) = (None, None, false, false);
    for a in args {
        let l = a.to_ascii_lowercase();
        if l.starts_with("/v:") { server = Some(a[3..].to_string()); }
        else if l == "/f" { full = true; }
        else if l == "/admin" { admin = true; }
        else if !a.starts_with('/') { file = Some(a); }
    }
    // a file or a computer is connected from Quick Connect, whatever page is open
    if file.is_some() || server.is_some() { set_view(h, 0); }
    let mut go = false;
    let from_file = file.is_some();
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
        quick_show_cred(h);
        go = true;
    }
    if full { set_slider(h, 8); ST.with(|s| s.borrow_mut().no_persist = true); }
    // with a computer or a file, /admin is for that connection; on its own it is for every connection of this run
    if admin && go { set_check(h, ID_ADMIN, true); }
    if admin && !go { ST.with(|s| s.borrow_mut().admin = true); }
    if from_file { let _ = PostMessageW(Some(h), WM_ASK_FILE, WPARAM(0), LPARAM(0)); }
    else if go { let _ = PostMessageW(Some(h), WM_COMMAND, WPARAM(ID_CONNECT as usize), LPARAM(0)); }
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_CREATE => { ST.with(|s| s.borrow_mut().main = h); create_controls(h); LRESULT(0) }
        WM_SIZE => { if w.0 != SIZE_MINIMIZED as usize { layout_main(h); } LRESULT(0) }
        WM_MOVE => { place_drawer(h); LRESULT(0) }
        // while the drawer is open the title bar stays as it is: both are one program to the user
        WM_NCACTIVATE if drawer_open() || top_box().is_some() => DefWindowProcW(h, m, WPARAM(1), l),
        // the user finished dragging an edge: keep the size even if the app is later ended without closing
        WM_EXITSIZEMOVE => { if note_size(h) { cfg_save(); } LRESULT(0) }
        WM_GETMINMAXINFO => {
            let (mw, mh) = main_min_size();
            let mmi = &mut *(l.0 as *mut MINMAXINFO);
            mmi.ptMinTrackSize = POINT { x: mw, y: mh };
            LRESULT(0)
        }
        WM_RDP_EVENT => { on_event(h, (w.0 >> 16) as u32, (w.0 & 0xffff) as i32, l.0 as i32); LRESULT(0) }
        WM_ASK_FILE => { if cur_view() == 0 { ask_file(h); } LRESULT(0) }
        WM_UPDATE_AVAIL => { on_update_avail(h); LRESULT(0) }
        WM_UPDATE_READY => { apply_update(h); LRESULT(0) }
        WM_UPDATE_FAIL => { set_error(h, "Update failed (download or checksum)"); LRESULT(0) }
        WM_SESS_CLOSE => { close_session(h, HWND(w.0 as *mut c_void)); LRESULT(0) }
        WM_CONNECT_GO => { start_session(h, w.0 as u32, false); LRESULT(0) }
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
            if confirm_exit(h, false) { persist(h); let _ = DestroyWindow(h); }
            LRESULT(0)
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => main_edit_color(w, l),
        WM_CTLCOLORSTATIC => match main_static_color(w, l) { Some(r) => r, None => DefWindowProcW(h, m, w, l) },
        WM_ERASEBKGND => { paint_main_bg(h, HDC(w.0 as *mut c_void)); LRESULT(1) }
        WM_DRAWITEM => { draw_owner(l); LRESULT(1) }
        WM_HSCROLL => { update_summary(h); LRESULT(0) }
        WM_COMMAND => {
            let (id, note) = ((w.0 & 0xffff) as isize, ((w.0 >> 16) & 0xffff) as u32);
            match id {
                // Enter (IsDialogMessage sends IDOK = 1, which is also ID_SERVER; a text box never notifies 0)
                1 if note == 0 => enter_pressed(h),
                ID_THEME => toggle_theme(h),
                ID_CONNECT => { if cur_view() == 0 { connect(h) } }
                ID_SAVEBTN => save_connection(h, false),
                ID_SAVEGO => save_connection(h, true),
                ID_SAVEAS => quick_save_as(h),
                ID_CANCELBTN | ID_CLOSEX => edit_cancel(h),
                ID_VIEW_SET => set_view(h, 5),
                i if (ID_TAB0..ID_TAB0 + 4).contains(&i) => { FORM_TAB.with(|t| t.set((i - ID_TAB0) as usize)); layout_form(h); }
                i if (ID_DEPTH0..ID_DEPTH0 + 4).contains(&i) => { set_csel(h, ID_COLOR, (i - ID_DEPTH0) as i32); update_summary(h); }
                ID_THEMESEL if note == 1 => { if (csel(h, ID_THEMESEL) == 1) != DARK.with(|d| d.get()) { toggle_theme(h); } }
                ID_LOGLAST => open_last_log(),
                ID_LOGDIR => { ShellExecuteW(None, w!("open"), &HSTRING::from(log_dir().as_os_str()), None, None, SW_SHOWNORMAL); }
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
                ID_SEARCH if note == 0x100 || note == 0x200 => { let _ = InvalidateRect(Some(h), None, true); } // focus: the frame changes colour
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
                ID_PERF if note == 1 => { apply_preset(h, csel(h, ID_PERF).max(0) as usize); update_summary(h); }
                ID_USER if note == 1 => combo_cred_changed(h), // CBN_SELCHANGE
                ID_GWSEL if note == 1 => combo_gw_changed(h),
                ID_GWLOGON if note == 1 => { layout_form(h); sync_gw(h); }
                ID_GWCRED if note == 1 => gw_cred_changed(h),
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
            // no arguments arrive as an empty pointer; anything else is not from this app
            if cds.dw_data != 1 || cds.cb_data > 65536 { return LRESULT(0); }
            let bytes: &[u8] = if cds.lp_data.is_null() || cds.cb_data == 0 { &[] } else { std::slice::from_raw_parts(cds.lp_data as *const u8, cds.cb_data as usize) };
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
        let t0 = std::time::Instant::now();
        log_line(&format!("started, version {}", env!("CARGO_PKG_VERSION")));
        cfg_load();
        let (load_ms, dec_ms) = (t0.elapsed().as_millis(), DPAPI_MS.with(|m| m.get()));
        // old files are cleaned up beside the start: a large temp folder can take seconds to go through
        std::thread::spawn(|| { prune_logs(); sweep_temps(); });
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
        let mut rc = RECT { left: 0, top: 0, right: sc(MAIN_W), bottom: sc(MAIN_H) };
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
        let (mut ww, mut wh) = (rc.right - rc.left, rc.bottom - rc.top);
        // the size from last time, never smaller than the minimum or larger than the screen
        let last = ST.with(|s| s.borrow().win);
        // the first start: a comfortable size, if the screen has room for it
        if last.is_none() {
            ww = sc(FIRST_W).min(work.right - work.left).max(ww);
            wh = sc(FIRST_H).min(work.bottom - work.top).max(wh);
        }
        if let Some(z) = last {
            ww = (z.w * dpi() / z.dpi).min(work.right - work.left).max(ww);
            wh = (z.h * dpi() / z.dpi).min(work.bottom - work.top).max(wh);
        }
        let x = work.left + (work.right - work.left - ww) / 2;
        let y = work.top + (work.bottom - work.top - wh) / 2;

        let main_hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), w!("RustyMstsc"), w!("rusty-mstsc"),
            style | WS_VISIBLE | WS_CLIPCHILDREN, x, y, ww, wh,
            None, None, Some(hi.into()), None)?;
        set_dark_titlebar(main_hwnd);
        theme_scrollbars(main_hwnd);
        if last.is_some_and(|z| z.max) { let _ = ShowWindow(main_hwnd, SW_SHOWMAXIMIZED); }
        // last-used settings of Quick Connect
        DEFAULT_UI.with(|d| *d.borrow_mut() = ui_string(main_hwnd));
        let ui = ST.with(|s| s.borrow().ui.clone());
        ui_apply(main_hwnd, &ui);
        update_summary(main_hwnd);
        update_cred_btns(main_hwnd);
        let _ = SetFocus(Some(ctl(main_hwnd, ID_LIST)));
        apply_cli(main_hwnd);
        // cleanup previous exe after update, then background update check
        if let Ok(cur) = std::env::current_exe() { let _ = std::fs::remove_file(format!("{}.old", cur.display())); }
        let src = ST.with(|s| s.borrow().update.clone());
        if !src.is_empty() && src != "off" {
            let hw = main_hwnd.0 as isize;
            std::thread::spawn(move || check_update(hw, src));
        }
        let _ = bring_to_front(main_hwnd);
        // from here on the window reacts, and Windows ends the busy cursor
        let all = t0.elapsed().as_millis();
        log_line(&format!("ready after {all} ms: settings {load_ms} ms (of which {dec_ms} ms waiting for Windows decryption), window {} ms", all - load_ms));
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            if select_all_key(&msg) { continue; }
            let root = GetAncestor(msg.hwnd, GA_ROOT);
            if wheel_form(&msg) { continue; }
            if esc_drawer(&msg, root) { continue; }
            // dialog keys only for the launcher: session windows get Tab/Enter/Esc untouched
            let own = root == main_hwnd || root == drawer_win();
            if !own || !IsDialogMessageW(root, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if own && msg.message == WM_KEYDOWN && msg.wParam.0 == 9 { show_focus(); }
        }
        cfg_flush();
        log_line("closed");
    }
    Ok(())
}


// ================= tile grid (stage 5: replaces the ListView, same layout as the macOS grid) =================
// notification codes sent from the grid to the main window (high word of WM_COMMAND, id = ID_LIST)
const TN_ACTIVATE: u32 = 1; // double-click: connect (or edit a saved item)
const TN_CHANGED: u32 = 2;  // selection changed
const TN_MENU: u32 = 3;     // right-click: context menu
const TN_STAR: u32 = 4;     // star: toggle favorite
const TN_ACT: u32 = 10; // 10..13: a quick action on a card, left to right (see quick_action)
const TN_MORE: u32 = 5;     // the "..." button: context menu

#[derive(Clone, Default)]
struct Tile { title: String, sub: String, fav: bool, heart: bool, when: String, badges: Vec<String> } // badges of a credential: its password as dots; of a gateway: logon method, when it is used
#[derive(Default)]
struct TileSt { items: Vec<Tile>, sel: Vec<usize>, anchor: Option<usize>, scroll: i32, event_row: usize, hover: Option<usize> }
thread_local! {
    static TILES: RefCell<TileSt> = RefCell::new(TileSt::default());
}

// light and dark palettes; the dark flag is saved as theme= in the config
thread_local! {
    static DARK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

// colours of the design, written as 0xRRGGBB and turned into a COLORREF (0x00BBGGRR)
const fn hx(v: u32) -> COLORREF { COLORREF(((v & 0xff) << 16) | (v & 0xff00) | ((v >> 16) & 0xff)) }
struct Theme {
    bg: COLORREF,
    surface: COLORREF,
    border: COLORREF,
    accent: COLORREF,
    accent_hover: COLORREF,
    text: COLORREF,
    muted: COLORREF,
    subtle: COLORREF,
    nav_active_bg: COLORREF,
    nav_active_text: COLORREF,
    pill: COLORREF,
    track: COLORREF, // a switch that is off
    icon_bg: COLORREF,
    icon_fg: COLORREF,
    sel_bg: COLORREF,
    sel_border: COLORREF,
    hover_border: COLORREF,
}
impl Theme {
    fn from_dark(dark: bool) -> Self {
        if dark {
            // charcoal and zinc with red
            Theme {
                bg: hx(0x0f0f11), surface: hx(0x18181b), border: hx(0x27272a), accent: hx(0xdc2626), accent_hover: hx(0xef4444),
                text: hx(0xf4f4f5), muted: hx(0xa1a1aa), subtle: hx(0x71717a),
                nav_active_bg: hx(0x381f21), nav_active_text: hx(0xf87171),
                pill: hx(0x262629), track: hx(0x3f3f46), icon_bg: hx(0x381f21), icon_fg: hx(0xf87171),
                sel_bg: hx(0x2d1c1f), sel_border: hx(0xef4444), hover_border: hx(0x8b3537),
            }
        } else {
            // red and white
            Theme {
                bg: hx(0xfafafa), surface: hx(0xffffff), border: hx(0xe4e4e7), accent: hx(0xdc2626), accent_hover: hx(0xb91c1c),
                text: hx(0x18181b), muted: hx(0x52525b), subtle: hx(0xa1a1aa),
                nav_active_bg: hx(0xfef2f2), nav_active_text: hx(0xb91c1c),
                pill: hx(0xe4e4e7), track: hx(0xd4d4d8), icon_bg: hx(0xfee2e2), icon_fg: hx(0xdc2626),
                sel_bg: hx(0xfef2f2), sel_border: hx(0xef4444), hover_border: hx(0xf87171),
            }
        }
    }
}
// the palette for the current mode
fn pal() -> Theme { Theme::from_dark(DARK.with(|d| d.get())) }

// a filled, rounded box with an optional border (None = no border or no fill)
unsafe fn round_box(dc: HDC, r: RECT, fill: Option<COLORREF>, line: Option<COLORREF>, rad: i32) {
    let brush = match fill { Some(c) => CreateSolidBrush(c), None => HBRUSH(GetStockObject(NULL_BRUSH).0) };
    let pen = match line { Some(c) => CreatePen(PS_SOLID, 1, c), None => CreatePen(PS_NULL, 0, COLORREF(0)) };
    let ob = SelectObject(dc, HGDIOBJ(brush.0));
    let op = SelectObject(dc, HGDIOBJ(pen.0));
    let _ = RoundRect(dc, r.left, r.top, r.right, r.bottom, rad, rad);
    SelectObject(dc, ob);
    SelectObject(dc, op);
    if fill.is_some() { let _ = DeleteObject(HGDIOBJ(brush.0)); }
    let _ = DeleteObject(HGDIOBJ(pen.0));
}

unsafe fn fill_col(dc: HDC, r: RECT, c: COLORREF) {
    let b = CreateSolidBrush(c);
    let _ = FillRect(dc, &r, b);
    let _ = DeleteObject(HGDIOBJ(b.0));
}

// the size of a piece of text in the font currently selected in dc
unsafe fn text_sz(dc: HDC, s: &str) -> SIZE {
    let w: Vec<u16> = s.encode_utf16().collect();
    let mut sz = SIZE::default();
    let _ = GetTextExtentPoint32W(dc, &w, &mut sz);
    sz
}

// "Last connected" text for a device card
fn last_text(t: u64) -> String {
    if t == 0 { "Never".to_string() } else { ago(t) }
}

// tags on a device card: the credential (or the typed-in user name), then the gateway
fn device_badges(s: &State, d: &Device) -> Vec<String> {
    let mut v = Vec::new();
    let cred = s.creds.iter().find(|c| c.id == d.cred).map(|c| c.name.clone());
    v.push(cred.unwrap_or_else(|| if d.user.is_empty() { "Ask when required".to_string() } else { d.user.clone() }));
    let gw = gateway_label(s, d);
    if gw != "none" && !gw.is_empty() { v.push(ellipsize(&gw, 24)); }
    v
}

// the counts shown on the sidebar items
fn nav_count(id: isize) -> Option<usize> {
    ST.with(|s| {
        let s = s.borrow();
        let n = match id {
            ID_VIEW_FAV => Some(s.devices.iter().filter(|d| d.fav).count()),
            ID_VIEW_DEV => Some(s.devices.len()),
            ID_VIEW_CRED => Some(s.creds.len()),
            ID_VIEW_GW => Some(s.gws.len()),
            _ => None,
        };
        n
    })
}

// the buttons drawn by hand: primary red buttons, sidebar items with count pills, and outlined buttons
unsafe fn draw_owner(l: LPARAM) {
    let dis = &*(l.0 as *const DRAWITEMSTRUCT);
    let p = pal();
    let id = dis.CtlID as isize;
    let enabled = IsWindowEnabled(dis.hwndItem).as_bool();
    let mut buf = [0u16; 96];
    let n = GetWindowTextW(dis.hwndItem, &mut buf).max(0) as usize;
    let label = String::from_utf16_lossy(&buf[..n.min(buf.len())]);
    let r = dis.rcItem;
    let dc = dis.hDC;
    let nav = NAV.contains(&id);
    let side = nav || id == ID_THEME;
    SelectObject(dc, HGDIOBJ(ui_font(if nav { 14 } else if side { 13 } else { 12 }, 500, "Segoe UI").0));
    SetBkMode(dc, TRANSPARENT);
    let primary = matches!(id, ID_DEV_FAV | ID_BATCH_CONN);
    let selected = nav && NAV.get(cur_view() as usize) == Some(&id);
    let white = rgb(255, 255, 255);
    let (fill, line, ink) = if primary {
        (p.accent, None, white)
    } else if nav {
        if selected { (p.nav_active_bg, None, p.nav_active_text) } else { (p.surface, None, p.muted) }
    } else if id == ID_THEME {
        (p.surface, None, p.muted)
    } else {
        (p.surface, Some(p.border), if enabled { p.text } else { p.muted })
    };
    fill_col(dc, r, if side { p.surface } else { p.bg }); // the corners outside the rounding
    round_box(dc, r, Some(fill), line, sc(8));
    // the open view gets a red bar on its left edge, as in the design
    if selected {
        fill_col(dc, RECT { left: r.left, top: r.top + sc(8), right: r.left + sc(3), bottom: r.bottom - sc(8) }, p.accent);
    }
    let sz = text_sz(dc, &label);
    let tx = if side { r.left + sc(42) } else { r.left + (r.right - r.left - sz.cx) / 2 };
    let ty = r.top + (r.bottom - r.top - sz.cy) / 2;
    if id == ID_DEV_FAV {
        // a plus in front of the text
        draw_text(dc, tx + sc(9), ty, &label, ink);
        SelectObject(dc, HGDIOBJ(ui_font(11, 400, "Segoe MDL2 Assets").0));
        draw_text(dc, tx - sc(9), r.top + (r.bottom - r.top - text_sz(dc, "\u{E710}").cy) / 2, "\u{E710}", ink);
        return;
    }
    draw_text(dc, tx, ty, &label, ink);
    if side {
        let icon = match id {
            ID_VIEW_CONNECT => "\u{E945}", ID_VIEW_FAV => "\u{E734}", ID_VIEW_DEV => "\u{E977}", ID_VIEW_CRED => "\u{E8D7}", ID_VIEW_GW => "\u{EA18}", ID_VIEW_SET => "\u{E713}",
            _ => if DARK.with(|d| d.get()) { "\u{E706}" } else { "\u{E708}" },
        };
        let old = SelectObject(dc, HGDIOBJ(ui_font(16, 400, "Segoe MDL2 Assets").0));
        draw_text(dc, r.left + sc(14), r.top + (r.bottom - r.top - text_sz(dc, icon).cy) / 2, icon, ink);
        SelectObject(dc, old);
    }
    if let Some(c) = nav_count(id) {
        let cs = c.to_string();
        let cz = text_sz(dc, &cs);
        let pw = cz.cx + sc(12);
        let pill = RECT { left: r.right - sc(10) - pw, top: r.top + sc(8), right: r.right - sc(10), bottom: r.bottom - sc(8) };
        round_box(dc, pill, Some(p.pill), None, sc(10));
        draw_text(dc, pill.left + sc(6), pill.top + (pill.bottom - pill.top - cz.cy) / 2, &cs, p.muted);
    }
}

// the window background: the top bar, the sidebar with its caption and brand mark, and the page
unsafe fn paint_main_bg(h: HWND, dc: HDC) {
    let p = pal();
    let mut rc = RECT::default();
    let _ = GetClientRect(h, &mut rc);
    let top = sc(TOP_H);
    fill_col(dc, rc, p.bg);
    fill_col(dc, RECT { left: 0, top: 0, right: rc.right, bottom: top }, p.surface);
    fill_col(dc, RECT { left: 0, top, right: rc.right, bottom: top + 1 }, p.border);
    fill_col(dc, RECT { left: 0, top: top + 1, right: sc(SIDE_W), bottom: rc.bottom }, p.surface);
    fill_col(dc, RECT { left: sc(SIDE_W), top: top + 1, right: sc(SIDE_W) + 1, bottom: rc.bottom }, p.border);
    // the brand mark: a red tile with a monitor in it
    let mark = RECT { left: sc(12), top: sc(9), right: sc(36), bottom: sc(33) };
    round_box(dc, mark, Some(p.accent), None, sc(8));
    SetBkMode(dc, TRANSPARENT);
    SelectObject(dc, HGDIOBJ(ui_font(14, 400, "Segoe MDL2 Assets").0));
    let g = "\u{E7F4}";
    let gs = text_sz(dc, g);
    draw_text(dc, mark.left + (mark.right - mark.left - gs.cx) / 2, mark.top + (mark.bottom - mark.top - gs.cy) / 2, g, rgb(255, 255, 255));
    // the caption above the views
    SelectObject(dc, HGDIOBJ(ui_font(10, 600, "Segoe UI").0));
    draw_text(dc, sc(16), sc(54), "WORKSPACE", p.subtle);
    // the rule above Settings
    fill_col(dc, RECT { left: sc(10), top: rc.bottom - sc(96), right: sc(SIDE_W - 10), bottom: rc.bottom - sc(96) + 1 }, p.border);
    // the frame of the search box, with a magnifying glass
    let find = ctl(h, ID_SEARCH);
    if IsWindowVisible(find).as_bool() {
        let r = rect_in_parent(find);
        let f = RECT { left: r.left - sc(32), top: r.top - sc(6), right: r.right + sc(10), bottom: r.bottom + sc(6) };
        paint_field(dc, f, find);
        SelectObject(dc, HGDIOBJ(ui_font(13, 400, "Segoe MDL2 Assets").0));
        let g = "\u{E721}";
        draw_text(dc, f.left + sc(11), f.top + (f.bottom - f.top - text_sz(dc, g).cy) / 2, g, p.subtle);
    }
}

// one solid brush per colour, kept for the life of the program (a few colours at most)
fn static_brush(c: COLORREF) -> HBRUSH {
    thread_local! { static BRUSHES: RefCell<Vec<(u32, HBRUSH)>> = RefCell::new(vec![]); }
    BRUSHES.with(|b| {
        let mut b = b.borrow_mut();
        if let Some((_, h)) = b.iter().find(|(k, _)| *k == c.0) { return *h; }
        let h = unsafe { CreateSolidBrush(c) };
        b.push((c.0, h));
        h
    })
}

// labels on the main window: a solid background, so text that changes does not leave its old text behind
unsafe fn main_static_color(w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    let id = GetDlgCtrlID(HWND(l.0 as *mut c_void)) as isize;
    if matches!(id, ID_BRAND | ID_LINK | ID_HEAD | ID_SUB | ID_BATCH_LBL | ID_STATUS) {
        let dc = HDC(w.0 as *mut c_void);
        let p = pal();
        // the brand and the link sit on the top bar; the rest sits on the page
        let bg = if matches!(id, ID_BRAND | ID_LINK) { p.surface } else { p.bg };
        let ink = if matches!(id, ID_BRAND | ID_HEAD) { p.text } else { p.muted };
        SetTextColor(dc, ink);
        SetBkMode(dc, OPAQUE);
        SetBkColor(dc, bg);
        return Some(LRESULT(static_brush(bg).0 as isize));
    }
    None
}

// text boxes and drop-down lists on the main window follow the theme
unsafe fn main_edit_color(w: WPARAM, _l: LPARAM) -> LRESULT {
    let p = pal();
    let dc = HDC(w.0 as *mut c_void);
    SetTextColor(dc, p.text);
    SetBkColor(dc, p.surface);
    LRESULT(static_brush(p.surface).0 as isize)
}

// ================= controls painted by the app =================
// The standard controls keep their behaviour (keyboard, default button, drop-down list), but the app paints them:
// Windows' own themed painting ignores the dark palette and fades in on hover.
const SKIN_COMBO: usize = 1;
const SKIN_CHECK: usize = 2;
const SKIN_PUSH: usize = 3;
const SKIN_SWITCH: usize = 4;
const SKIN_SLIDER: usize = 6;

unsafe fn class_is(w: HWND, name: &str) -> bool {
    let mut b = [0u16; 32];
    let n = GetClassNameW(w, &mut b).max(0) as usize;
    String::from_utf16_lossy(&b[..n]).eq_ignore_ascii_case(name)
}
// a control's rectangle in its parent's client area
unsafe fn rect_in_parent(c: HWND) -> RECT {
    let mut r = RECT::default();
    let _ = GetWindowRect(c, &mut r);
    let mut pt = POINT { x: r.left, y: r.top };
    let _ = ScreenToClient(GetParent(c).unwrap_or_default(), &mut pt);
    RECT { left: pt.x, top: pt.y, right: pt.x + r.right - r.left, bottom: pt.y + r.bottom - r.top }
}
unsafe fn window_text(c: HWND) -> String {
    let mut b = [0u16; 260];
    let n = GetWindowTextW(c, &mut b).max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}
// the colour behind a control: the card it is on, or the page
unsafe fn behind(c: HWND) -> COLORREF {
    let p = pal();
    let parent = GetParent(c).unwrap_or_default();
    if parent == drawer_win() || is_box(parent) { return p.surface; }
    if parent != host_win() { return p.bg; }
    let r = rect_in_parent(c);
    let (x, y) = ((r.left + r.right) / 2, r.top + 2);
    let card = LAYOUT.with(|l| l.borrow().it.iter().rev().find_map(|i| match i {
        It::Card(k, tint) if x >= k.left && x < k.right && y >= k.top && y < k.bottom => Some(*tint), _ => None }));
    match card { Some(true) => p.sel_bg, Some(false) => p.surface, None => if drawer_open() { p.surface } else { p.bg } }
}

// hands every standard control in a window to skin_proc
unsafe fn skin_children(parent: HWND) {
    let mut c = GetWindow(parent, GW_CHILD).unwrap_or_default();
    while !c.0.is_null() {
        let kind = if class_is(c, "combobox") { SKIN_COMBO }
            else if class_is(c, "msctls_trackbar32") { SKIN_SLIDER }
            else if class_is(c, "button") {
                match GetWindowLongW(c, GWL_STYLE) & 0xF { 0 | 1 => SKIN_PUSH, 3 if SWITCHES.iter().any(|s| s.0 == GetDlgCtrlID(c) as isize) => SKIN_SWITCH, 3 => SKIN_CHECK, _ => 0 }
            } else { 0 };
        if kind != 0 { let _ = SetWindowSubclass(c, Some(skin_proc), 1, kind); }
        c = GetWindow(c, GW_HWNDNEXT).unwrap_or_default();
    }
}

unsafe extern "system" fn skin_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM, _id: usize, kind: usize) -> LRESULT {
    match m {
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(h, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(h, &mut rc);
            // the text part of an editable drop-down is a window of its own: leave it alone
            let mut c = GetWindow(h, GW_CHILD).unwrap_or_default();
            while !c.0.is_null() {
                if IsWindowVisible(c).as_bool() { let r = rect_in_parent(c); ExcludeClipRect(dc, r.left, r.top, r.right, r.bottom); }
                c = GetWindow(c, GW_HWNDNEXT).unwrap_or_default();
            }
            let mem = CreateCompatibleDC(Some(dc));
            let bmp = CreateCompatibleBitmap(dc, rc.right.max(1), rc.bottom.max(1));
            let ob = SelectObject(mem, HGDIOBJ(bmp.0));
            let of = SelectObject(mem, HGDIOBJ(SendMessageW(h, WM_GETFONT, None, None).0 as *mut c_void));
            SetBkMode(mem, TRANSPARENT);
            paint_skin(h, mem, rc, kind);
            let _ = BitBlt(dc, 0, 0, rc.right, rc.bottom, Some(mem), 0, 0, SRCCOPY);
            SelectObject(mem, of);
            SelectObject(mem, ob);
            let _ = DeleteObject(HGDIOBJ(bmp.0));
            let _ = DeleteDC(mem);
            let _ = EndPaint(h, &ps);
            return LRESULT(0);
        }
        _ => {}
    }
    let r = DefSubclassProc(h, m, w, l);
    // these can make a control draw itself directly, so it is painted again afterwards
    let dragging = m == WM_MOUSEMOVE && kind == SKIN_SLIDER && w.0 & 1 != 0;
    if dragging || matches!(m, WM_ENABLE | WM_SETTEXT | WM_SETFOCUS | WM_KILLFOCUS | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK
        | WM_KEYDOWN | WM_KEYUP | WM_CHAR | WM_COMMAND | WM_CAPTURECHANGED | WM_MOUSEWHEEL | WM_MOUSELEAVE | WM_UPDATEUISTATE
        | BM_SETCHECK | BM_SETSTATE | BM_SETSTYLE | CB_SETCURSEL | CB_RESETCONTENT | CB_SHOWDROPDOWN)
        || (kind == SKIN_SLIDER && m > WM_USER) && !matches!(m, 0x419 | 0x41A) {
        let _ = InvalidateRect(Some(h), None, false);
    }
    r
}

unsafe fn paint_skin(h: HWND, dc: HDC, rc: RECT, kind: usize) {
    let p = pal();
    let white = rgb(255, 255, 255);
    let on = IsWindowEnabled(h).as_bool();
    let focus = GetFocus() == h;
    let ink = if on { p.text } else { p.muted };
    fill_col(dc, rc, behind(h));
    let mid = |s: &str| (rc.bottom - text_sz(dc, s).cy) / 2;
    match kind {
        SKIN_COMBO => {
            let line = if focus { p.accent } else { p.border };
            round_box(dc, rc, Some(if on { p.surface } else { p.bg }), Some(line), sc(8));
            let i = SendMessageW(h, CB_GETCURSEL, None, None).0;
            if i >= 0 && GetWindowLongW(h, GWL_STYLE) & 3 == 3 {
                let n = SendMessageW(h, CB_GETLBTEXTLEN, Some(WPARAM(i as usize)), None).0.max(0) as usize;
                let mut b = vec![0u16; n + 1];
                SendMessageW(h, CB_GETLBTEXT, Some(WPARAM(i as usize)), Some(LPARAM(b.as_mut_ptr() as isize)));
                let s = fit(dc, &String::from_utf16_lossy(&b[..n]), rc.right - sc(38));
                draw_text(dc, sc(11), mid(&s), &s, ink);
            }
            // the arrow
            let (ax, ay, k) = (rc.right - sc(17), rc.bottom / 2 + sc(2), sc(4));
            let pen = CreatePen(PS_SOLID, sc(1).max(1), p.muted);
            let op = SelectObject(dc, HGDIOBJ(pen.0));
            let _ = MoveToEx(dc, ax - k, ay - k, None);
            let _ = LineTo(dc, ax, ay);
            let _ = LineTo(dc, ax + k + 1, ay - k - 1);
            SelectObject(dc, op);
            let _ = DeleteObject(HGDIOBJ(pen.0));
        }
        SKIN_CHECK => {
            let checked = SendMessageW(h, BM_GETCHECK, None, None).0 == 1;
            let k = sc(14);
            let y = (rc.bottom - k) / 2;
            let b = RECT { left: 0, top: y, right: k, bottom: y + k };
            let fill = if checked { if on { p.accent } else { p.muted } } else { p.surface };
            round_box(dc, b, Some(fill), Some(if checked { fill } else if focus { p.accent } else { p.muted }), sc(4));
            if checked {
                let pen = CreatePen(PS_SOLID, sc(2), white);
                let op = SelectObject(dc, HGDIOBJ(pen.0));
                let _ = MoveToEx(dc, sc(3), y + sc(7), None);
                let _ = LineTo(dc, sc(6), y + sc(10));
                let _ = LineTo(dc, sc(11), y + sc(4));
                SelectObject(dc, op);
                let _ = DeleteObject(HGDIOBJ(pen.0));
            }
            let s = window_text(h);
            draw_text(dc, k + sc(6), mid(&s), &s, ink);
            if focus {
                let sz = text_sz(dc, &s);
                fill_col(dc, RECT { left: k + sc(6), top: mid(&s) + sz.cy, right: k + sc(6) + sz.cx, bottom: mid(&s) + sz.cy + 1 }, p.accent);
            }
        }
        SKIN_PUSH => {
            let id = GetDlgCtrlID(h) as isize;
            let drawer = drawer_open();
            let down = SendMessageW(h, BM_GETSTATE, None, None).0 & 4 != 0;
            let tab = (ID_TAB0..ID_TAB0 + 4).contains(&id);
            let choice = is_box(GetParent(h).unwrap_or_default());
            let red = if choice { id == CHOICE_MAIN || id == 1 } else { matches!(id, ID_CONNECT | ID_SAVEBTN) } || tab && FORM_TAB.with(|t| t.get()) as isize == id - ID_TAB0;
            let tint = (ID_DEPTH0..ID_DEPTH0 + 4).contains(&id) && csel(ST.with(|s| s.borrow().main), ID_COLOR) as isize == id - ID_DEPTH0;
            let link = choice && id == CHOICE_LINK;
            let (fill, line, ink) = if link { (p.surface, p.surface, p.nav_active_text) } else if red { let c = if down { p.accent_hover } else { p.accent }; (c, c, white) }
                else if tint { (p.sel_bg, p.accent, p.nav_active_text) }
                else if tab && !drawer { (p.surface, p.surface, p.muted) }
                else { (if down { p.pill } else { p.surface }, p.border, ink) };
            round_box(dc, rc, Some(fill), Some(if focus && !(choice && red) { if red { p.text } else { p.accent } } else { line }), sc(8));
            // an icon in front of the text
            let icon = match id {
                ID_CONNECT | ID_SAVEGO => "\u{E768}",
                ID_LOGDIR => "\u{E8A5}",
                _ if link => "\u{E8A7}",
                _ if choice && window_text(h) == OPEN_LOG => "\u{E8A5}",
                _ if tab && !drawer => TAB_ICONS[(id - ID_TAB0) as usize],
                _ => "",
            };
            let mut s = window_text(h);
            if tab && drawer && s.starts_with("Local ") { s = s[6..].to_string(); }
            let small = tab || (ID_DEPTH0..ID_DEPTH0 + 4).contains(&id);
            SelectObject(dc, HGDIOBJ(if id == ID_CLOSEX { ui_font(12, 400, "Segoe MDL2 Assets") } else { ui_font(if small { 12 } else { 13 }, if link { 400 } else { 600 }, "Segoe UI") }.0));
            let sz = text_sz(dc, &s);
            let iw = if icon.is_empty() { 0 } else { sc(20) };
            let x = (rc.right - sz.cx - iw) / 2;
            draw_text(dc, x + iw, (rc.bottom - sz.cy) / 2, &s, ink);
            if iw > 0 {
                SelectObject(dc, HGDIOBJ(ui_font(13, 400, "Segoe MDL2 Assets").0));
                draw_text(dc, x, (rc.bottom - text_sz(dc, icon).cy) / 2, icon, ink);
            }
        }
        SKIN_SWITCH => {
            let checked = SendMessageW(h, BM_GETCHECK, None, None).0 == 1;
            round_box(dc, rc, Some(p.surface), Some(if focus { p.accent } else { p.border }), sc(10));
            // the switch: a rounded track with a white knob
            let (tw, th) = (sc(38), sc(20));
            let (x, y) = (rc.right - sc(14) - tw, (rc.bottom - th) / 2);
            round_box(dc, RECT { left: x, top: y, right: x + tw, bottom: y + th }, Some(if checked { p.accent } else { p.track }), None, th);
            let k = if checked { x + tw - th + sc(2) } else { x + sc(2) };
            round_box(dc, RECT { left: k, top: y + sc(2), right: k + th - sc(3), bottom: y + th - sc(1) }, Some(white), None, th);
            let id = GetDlgCtrlID(h) as isize;
            let (name, about) = SWITCHES.iter().find(|s| s.0 == id).map_or(("", ""), |s| (s.1, s.2));
            let big = rc.bottom > sc(50); // the drawer has no room for the explanation
            SelectObject(dc, HGDIOBJ(ui_font(13, if big { 600 } else { 400 }, "Segoe UI").0));
            let name = fit(dc, name, x - sc(22));
            draw_text(dc, sc(14), if big { sc(11) } else { mid(&name) }, &name, p.text);
            if big {
                SelectObject(dc, HGDIOBJ(ui_font(12, 400, "Segoe UI").0));
                draw_text(dc, sc(14), sc(32), &fit(dc, about, x - sc(22)), p.muted);
            }
        }
        SKIN_SLIDER => {
            let (mut ch, mut th) = (RECT::default(), RECT::default());
            SendMessageW(h, 0x41A, None, Some(LPARAM(&mut ch as *mut RECT as isize))); // TBM_GETCHANNELRECT
            SendMessageW(h, 0x419, None, Some(LPARAM(&mut th as *mut RECT as isize))); // TBM_GETTHUMBRECT
            let (cx, cy, k) = ((th.left + th.right) / 2, rc.bottom / 2, sc(8));
            let bar = |a: i32, b: i32, c: COLORREF| round_box(dc, RECT { left: a, top: cy - sc(2), right: b, bottom: cy + sc(3) }, Some(c), None, sc(4));
            bar(ch.left, ch.right, p.border);
            bar(ch.left, cx, p.accent);
            round_box(dc, RECT { left: cx - k, top: cy - k, right: cx + k, bottom: cy + k }, Some(p.accent), Some(if focus { p.text } else { p.accent }), k * 2);
        }
        _ => {}
    }
}

// the scroll bars follow the theme (Windows 10 1809+ and 11; older versions keep the light ones)
unsafe fn theme_scrollbars(h: HWND) { for c in [host_win(), ctl(h, ID_LIST)] { theme_scroll(c); } }
unsafe fn theme_scroll(c: HWND) {
    let name = if DARK.with(|d| d.get()) { w!("DarkMode_Explorer") } else { w!("Explorer") };
    let _ = SetWindowTheme(c, name, PCWSTR::null());
}
// the title bar follows the theme (Windows 10 1809+ and 11)
unsafe fn set_dark_titlebar(h: HWND) {
    let v: i32 = if DARK.with(|d| d.get()) { 1 } else { 0 };
    let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &v as *const i32 as *const c_void, std::mem::size_of::<i32>() as u32);
}

// switch light and dark, remember it, and repaint everything
unsafe fn toggle_theme(h: HWND) {
    let dark = !DARK.with(|d| d.get());
    DARK.with(|d| d.set(dark));
    set_text(h, ID_THEME, if dark { "Switch to Light Mode" } else { "Switch to Dark Mode" });
    set_csel(h, ID_THEMESEL, dark as i32);
    set_dark_titlebar(h);
    theme_scrollbars(h);
    persist(h);
    repaint_tree(h);
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}

// columns, card width and card height for a client width (in pixels)
fn tile_geom(w: i32) -> (usize, i32, i32) {
    let gap = sc(8);
    let gateways = cur_view() == 4;
    let min = sc(if gateways { 344 } else { 280 });
    let cols = ((w - gap) / (min + gap)).max(1);
    let tw = ((w - gap * (cols + 1)) / cols).max(1);
    (cols as usize, tw, sc(if gateways { 106 } else { 112 }))
}
// the credentials are a table: a header, then one row each
const TABLE_HEAD: i32 = 42;
const TABLE_ROW: i32 = 46;
// the Edit and Delete buttons of a saved item: `right` and `mid` are the right end and the middle of the pair
fn pair_rects(right: i32, mid: i32) -> [RECT; 2] {
    let (k, top) = (sc(28), mid - sc(14));
    let at = |x: i32| RECT { left: x, top, right: x + k, bottom: top + k };
    [at(right - 2 * k - sc(5)), at(right - k)]
}
// the height of everything in the grid
fn list_height(w: i32, n: usize) -> i32 {
    let gap = sc(8);
    if cur_view() == 3 { return 2 * gap + sc(TABLE_HEAD) + n as i32 * sc(TABLE_ROW); }
    let (cols, _, th) = tile_geom(w);
    gap + n.div_ceil(cols) as i32 * (th + gap)
}

// which card is under (x, y), and where: 0 body, 1 star, 2 "..." button, 3-6 the quick actions in the footer.
// Saved credentials and gateways only have 5 (edit) and 6 (delete)
fn tile_hit(w: i32, x: i32, y: i32, scroll: i32, n: usize) -> Option<(usize, u8)> {
    let gap = sc(8);
    let pair = |right: i32, mid: i32, x: i32, y: i32| pair_rects(right, mid).iter().position(|b| x >= b.left && x < b.right && y >= b.top && y < b.bottom).map_or(0, |k| 5 + k as u8);
    if cur_view() == 3 {
        let yy = y + scroll - gap - sc(TABLE_HEAD);
        if x < gap || x >= w - gap || yy < 0 { return None; }
        let i = (yy / sc(TABLE_ROW)) as usize;
        return (i < n).then(|| (i, pair(w - gap - sc(16), sc(TABLE_ROW) / 2, x, yy - i as i32 * sc(TABLE_ROW))));
    }
    let (cols, tw, th) = tile_geom(w);
    let (xx, yy) = (x - gap, y + scroll - gap);
    if xx < 0 || yy < 0 { return None; }
    let (step_x, step_y) = (tw + gap, th + gap);
    let (col, row) = ((xx / step_x) as usize, (yy / step_y) as usize);
    if col >= cols { return None; }
    let i = row * cols + col;
    if i >= n { return None; }
    let (lx, ly) = (xx - col as i32 * step_x, yy - row as i32 * step_y);
    if lx >= tw || ly >= th { return None; }
    if cur_view() == 4 { return Some((i, pair(tw - sc(16), sc(28), lx, ly))); }
    let pad = sc(14);
    let zone = if ly < sc(30) {
        if lx >= tw - sc(26) { 2 } else if lx >= tw - sc(56) { 1 } else { 0 }
    } else if ly >= th - sc(30) && ly < th - sc(6) {
        // four 24-unit buttons, 28 apart, right-aligned in the footer
        let start = tw - pad - sc(108);
        let slot = (lx - start) / sc(28);
        if lx >= start && lx < start + sc(108) && lx - start - slot * sc(28) < sc(24) { 3 + slot as u8 } else { 0 }
    } else {
        0
    };
    Some((i, zone))
}

fn ellipsize(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() } else { s.chars().take(max.saturating_sub(1)).collect::<String>() + "\u{2026}" }
}

unsafe fn draw_text(dc: HDC, x: i32, y: i32, s: &str, col: COLORREF) {
    SetTextColor(dc, col);
    let w: Vec<u16> = s.encode_utf16().collect();
    let _ = TextOutW(dc, x, y, &w);
}

// the grid is drawn off screen and copied in one go, so it does not flicker
unsafe fn paint_tiles(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let mut rc = RECT::default();
    let _ = GetClientRect(hwnd, &mut rc);
    let (w, hgt) = (rc.right - rc.left, rc.bottom - rc.top);
    let mem = CreateCompatibleDC(Some(dc));
    let bmp = CreateCompatibleBitmap(dc, w.max(1), hgt.max(1));
    let old = SelectObject(mem, HGDIOBJ(bmp.0));
    draw_tiles(mem, w, hgt);
    let _ = BitBlt(dc, 0, 0, w, hgt, Some(mem), 0, 0, SRCCOPY);
    SelectObject(mem, old);
    let _ = DeleteObject(HGDIOBJ(bmp.0));
    let _ = DeleteDC(mem);
    let _ = EndPaint(hwnd, &ps);
}

// a font by size (CSS pixels), weight and face, made once and kept for the life of the program
thread_local! { static FONTS: RefCell<Vec<((i32, i32, &'static str), usize)>> = RefCell::new(vec![]); }
unsafe fn ui_font(px: i32, weight: i32, face: &'static str) -> HFONT {
    let key = (sc(px), weight, face);
    let hit = FONTS.with(|f| f.borrow().iter().find(|(k, _)| *k == key).map(|(_, h)| *h));
    if let Some(h) = hit { return HFONT(h as *mut c_void); }
    let fw = wide(face);
    let f = CreateFontW(-key.0, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, PCWSTR(fw.as_ptr()));
    FONTS.with(|f2| f2.borrow_mut().push((key, f.0 as usize)));
    f
}

// the text cut to fit a width, with an ellipsis at the end (measured in the font selected in dc)
unsafe fn fit(dc: HDC, s: &str, max: i32) -> String {
    if text_sz(dc, s).cx <= max { return s.to_string(); }
    let chars: Vec<char> = s.chars().collect();
    for n in (0..chars.len()).rev() {
        let t: String = chars[..n].iter().collect::<String>() + "\u{2026}";
        if text_sz(dc, &t).cx <= max { return t; }
    }
    "\u{2026}".to_string()
}

// the card grid: each card has an icon, the name and the computer, tags, and a footer with the last
// connection; the card under the pointer shows its quick actions
unsafe fn draw_tiles(dc: HDC, w: i32, hgt: i32) {
    let rc = RECT { left: 0, top: 0, right: w, bottom: hgt };
    let p = pal();
    fill_col(dc, rc, p.bg);
    let (items, sel, scroll, hover) = TILES.with(|t| { let t = t.borrow(); (t.items.clone(), t.sel.clone(), t.scroll, t.hover) });
    SetBkMode(dc, TRANSPARENT);
    if cur_view() >= 3 { draw_saved(dc, w, hgt, &items, &sel, scroll, hover); return; }
    let f_title = ui_font(14, 600, "Segoe UI");
    let f_mono = ui_font(12, 400, "Consolas");
    let f_small = ui_font(11, 400, "Segoe UI");
    let f_icon = ui_font(16, 400, "Segoe MDL2 Assets");
    let f_action = ui_font(12, 400, "Segoe MDL2 Assets");
    let (cols, tw, th) = tile_geom(w);
    let gap = sc(8);
    let pad = sc(14);
    let white = rgb(255, 255, 255);
    let amber = rgb(251, 191, 36);
    let rose = rgb(251, 113, 133);
    for (i, t) in items.iter().enumerate() {
        let x = gap + (i % cols) as i32 * (tw + gap);
        let y = gap + (i / cols) as i32 * (th + gap) - scroll;
        if y + th < 0 || y > hgt { continue; }
        let on = sel.contains(&i);
        let hov = hover == Some(i);
        let card = RECT { left: x, top: y, right: x + tw, bottom: y + th };
        let edge = if on { p.sel_border } else if hov { p.hover_border } else { p.border };
        round_box(dc, card, Some(if on { p.sel_bg } else { p.surface }), Some(edge), sc(12));
        // icon: a monitor, or a tick when the card is selected
        let ic = RECT { left: x + pad, top: y + pad, right: x + pad + sc(36), bottom: y + pad + sc(36) };
        round_box(dc, ic, Some(if on { p.accent } else { p.icon_bg }), None, sc(8));
        SelectObject(dc, HGDIOBJ(f_icon.0));
        let glyph = if on { "\u{E73E}" } else { "\u{E7F4}" };
        let gs = text_sz(dc, glyph);
        draw_text(dc, ic.left + (sc(36) - gs.cx) / 2, ic.top + (sc(36) - gs.cy) / 2, glyph, if on { white } else { p.icon_fg });
        // name and computer, cut to the room left beside the star
        let tx = ic.right + sc(12);
        let max_w = x + tw - sc(50) - tx;
        SelectObject(dc, HGDIOBJ(f_title.0));
        draw_text(dc, tx, y + pad - sc(1), &fit(dc, &t.title, max_w), p.text);
        SelectObject(dc, HGDIOBJ(f_mono.0));
        draw_text(dc, tx, y + pad + sc(20), &fit(dc, &t.sub, max_w), p.muted);
        // tags in small pills
        SelectObject(dc, HGDIOBJ(f_small.0));
        let mut bx = x + pad;
        for b in &t.badges {
            let s = fit(dc, b, sc(180));
            let bs = text_sz(dc, &s);
            let pill = RECT { left: bx, top: y + sc(56), right: bx + bs.cx + sc(14), bottom: y + sc(74) };
            if pill.right > x + tw - pad { break; }
            round_box(dc, pill, Some(p.pill), None, sc(6));
            draw_text(dc, bx + sc(7), y + sc(56) + (sc(18) - bs.cy) / 2, &s, p.muted);
            bx = pill.right + sc(6);
        }
        // star (favourites) and the "..." menu, top right
        SelectObject(dc, HGDIOBJ(f_icon.0));
        if t.heart {
            let (g, col) = if t.fav { ("\u{E735}", amber) } else { ("\u{E734}", p.subtle) };
            draw_text(dc, x + tw - sc(42), y + sc(10), g, col);
        }
        draw_text(dc, x + tw - sc(22), y + sc(10), "\u{E712}", p.muted);
        // footer: a rule, the last connection, and on hover the quick actions
        let fy = y + th - sc(34);
        fill_col(dc, RECT { left: x + pad, top: fy, right: x + tw - pad, bottom: fy + 1 }, p.border);
        SelectObject(dc, HGDIOBJ(f_small.0));
        draw_text(dc, x + pad, fy + sc(9), &t.when, p.subtle);
        if hov {
            // connect, edit, duplicate, delete
            let start = x + tw - pad - sc(108);
            let top = y + th - sc(30);
            for slot in 0..4 {
                let (g, fg, bg) = match slot {
                    0 => ("\u{E768}", white, Some(p.accent)),
                    1 => ("\u{E70F}", p.muted, Some(p.surface)),
                    2 => ("\u{E8C8}", p.muted, Some(p.surface)),
                    _ => ("\u{E74D}", rose, Some(p.surface)),
                };
                let b = RECT { left: start + slot * sc(28), top, right: start + slot * sc(28) + sc(24), bottom: top + sc(24) };
                round_box(dc, b, bg, if slot == 0 { None } else { Some(p.border) }, sc(6));
                SelectObject(dc, HGDIOBJ(f_action.0));
                let gs = text_sz(dc, g);
                draw_text(dc, b.left + (sc(24) - gs.cx) / 2, b.top + (sc(24) - gs.cy) / 2, g, fg);
            }
        }
    }
}

// the saved credentials as a table, the saved gateways as cards; both show their Edit and Delete buttons all the time
unsafe fn draw_saved(dc: HDC, w: i32, hgt: i32, items: &[Tile], sel: &[usize], scroll: i32, hover: Option<usize>) {
    let p = pal();
    let table = cur_view() == 3;
    let (gap, pad) = (sc(8), sc(16));
    let (f_title, f_mono) = (ui_font(14, 600, "Segoe UI"), ui_font(13, 400, "Consolas"));
    let (f_text, f_small, f_icon) = (ui_font(13, 400, "Segoe UI"), ui_font(12, 400, "Segoe UI"), ui_font(13, 400, "Segoe MDL2 Assets"));
    // text with its middle at `mid`
    let put = |f: HFONT, x: i32, mid: i32, s: &str, max: i32, c: COLORREF| {
        SelectObject(dc, HGDIOBJ(f.0));
        let s = fit(dc, s, max);
        draw_text(dc, x, mid - text_sz(dc, &s).cy / 2, &s, c);
    };
    let wide = |f: HFONT, s: &str| { SelectObject(dc, HGDIOBJ(f.0)); text_sz(dc, s).cx };
    let buttons = |right: i32, mid: i32| for (b, g) in pair_rects(right, mid).into_iter().zip(["\u{E70F}", "\u{E74D}"]) {
        round_box(dc, b, Some(p.surface), Some(p.border), sc(10));
        put(f_icon, b.left + (b.right - b.left - wide(f_icon, g)) / 2, (b.top + b.bottom) / 2, g, sc(28), p.text);
    };
    if items.is_empty() {
        put(f_text, gap, gap + sc(12), if table { "No saved credentials yet" } else { "No saved gateways yet" }, w, p.muted);
        return;
    }
    if table {
        let (left, right, top) = (gap, w - gap, gap - scroll);
        let tw = right - left;
        let (hh, rh) = (sc(TABLE_HEAD), sc(TABLE_ROW));
        let whole = RECT { left, top, right, bottom: top + hh + items.len() as i32 * rh };
        round_box(dc, whole, Some(p.surface), None, sc(16));
        // where the columns start
        let col = [left + pad, left + tw * 27 / 100, left + tw * 53 / 100, left + tw * 69 / 100];
        let act = right - pad;
        let f_head = ui_font(13, 600, "Segoe UI");
        for (x, t) in col.into_iter().zip(["Friendly Name", "User Account", "Password", "Modified"]) { put(f_head, x, top + hh / 2, t, tw, p.text); }
        put(f_head, act - wide(f_head, "Actions"), top + hh / 2, "Actions", tw, p.text);
        for (i, t) in items.iter().enumerate() {
            let y = top + hh + i as i32 * rh;
            if y + rh < 0 || y > hgt { continue; }
            let mid = y + rh / 2;
            if sel.contains(&i) {
                // inside the rounded corners of the last row
                let row = RECT { left, top: y, right, bottom: y + rh };
                if i + 1 == items.len() { round_box(dc, row, Some(p.sel_bg), None, sc(16)); fill_col(dc, RECT { bottom: y + rh / 2, ..row }, p.sel_bg); }
                else { fill_col(dc, row, p.sel_bg); }
            }
            fill_col(dc, RECT { left, top: y, right, bottom: y + 1 }, p.border);
            put(f_title, col[0], mid, &t.title, col[1] - col[0] - sc(10), p.text);
            put(f_mono, col[1], mid, &t.sub, col[2] - col[1] - sc(10), p.muted);
            put(f_text, col[2], mid, t.badges.first().map_or("", |b| b), col[3] - col[2] - sc(8), p.muted);
            // a narrow window has room for the day only
            let room = act - sc(61 + 8) - col[3];
            put(f_small, col[3], mid, if wide(f_small, &t.when) > room { t.when.split(' ').next().unwrap_or("") } else { &t.when }, room, p.subtle);
            buttons(act, mid);
        }
        round_box(dc, whole, None, Some(p.border), sc(16));
        return;
    }
    let (cols, tw, th) = tile_geom(w);
    for (i, t) in items.iter().enumerate() {
        let x = gap + (i % cols) as i32 * (tw + gap);
        let y = gap + (i / cols) as i32 * (th + gap) - scroll;
        if y + th < 0 || y > hgt { continue; }
        let on = sel.contains(&i);
        let edge = if on { p.sel_border } else if hover == Some(i) { p.hover_border } else { p.border };
        round_box(dc, RECT { left: x, top: y, right: x + tw, bottom: y + th }, Some(if on { p.sel_bg } else { p.surface }), Some(edge), sc(16));
        let ic = RECT { left: x + pad, top: y + sc(14), right: x + pad + sc(36), bottom: y + sc(50) };
        round_box(dc, ic, Some(p.icon_bg), None, sc(10));
        let (f_globe, globe) = (ui_font(17, 400, "Segoe MDL2 Assets"), "\u{E774}");
        put(f_globe, ic.left + (sc(36) - wide(f_globe, globe)) / 2, y + sc(32), globe, sc(36), p.icon_fg);
        let right = x + tw - pad;
        let tx = ic.right + sc(12);
        let room = right - sc(61 + 8) - tx;
        put(f_title, tx, y + sc(23), &t.title, room, p.text);
        put(f_mono, tx, y + sc(41), &t.sub, room, p.muted);
        buttons(right, y + sc(28));
        fill_col(dc, RECT { left: x + pad, top: y + sc(64), right, bottom: y + sc(64) + 1 }, p.border);
        // the footer: how it signs in on the left, when it is used and the date on the right
        let mid = y + sc(85);
        let how = t.badges.first().map_or("", |b| b);
        let used = |date: &str| format!("{}  \u{B7}  {date}", t.badges.get(1).map_or("", |b| b));
        // no room for everything: the day without the time
        let mut when = used(&t.when);
        if wide(f_text, how) + wide(f_small, &when) + sc(12) > tw - 2 * pad { when = used(t.when.split(' ').next().unwrap_or("")); }
        let ww = wide(f_small, &when);
        put(f_small, right - ww, mid, &when, tw, p.subtle);
        put(f_text, x + pad, mid, how, right - ww - sc(12) - x - pad, p.muted);
    }
}

unsafe fn repaint_hwnd(hwnd: HWND) { let _ = InvalidateRect(Some(hwnd), None, true); }

// clamps the scroll position, tells the scroll bar, and repaints
unsafe fn set_tile_scroll(hwnd: HWND, want: i32) {
    let mut rc = RECT::default();
    let _ = GetClientRect(hwnd, &mut rc);
    let (w, hgt) = (rc.right - rc.left, rc.bottom - rc.top);
    let content = list_height(w, TILES.with(|t| t.borrow().items.len()));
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
        (WM_LBUTTONDOWN, Some((i, z))) if (3..=6).contains(&z) => {
            select_click(i, false, false);
            TILES.with(|t| t.borrow_mut().event_row = i);
            repaint_hwnd(hwnd);
            tile_notify(TN_ACT + (z - 3) as u32);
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
        WM_MOUSEMOVE => {
            let x = (lp.0 & 0xffff) as i16 as i32;
            let y = ((lp.0 >> 16) & 0xffff) as i16 as i32;
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let (scroll, n) = TILES.with(|t| { let t = t.borrow(); (t.scroll, t.items.len()) });
            let now = tile_hit(rc.right - rc.left, x, y, scroll, n).map(|(i, _)| i);
            if TILES.with(|t| t.borrow().hover) != now {
                TILES.with(|t| t.borrow_mut().hover = now);
                repaint_hwnd(hwnd);
            }
            // ask for WM_MOUSELEAVE, so the card is let go when the pointer leaves the grid
            let mut tme = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            let _ = TrackMouseEvent(&mut tme);
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            TILES.with(|t| t.borrow_mut().hover = None);
            repaint_hwnd(hwnd);
            LRESULT(0)
        }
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
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap(), // without one the busy cursor from the start stays on
        hbrBackground: GetSysColorBrush(COLOR_WINDOW), ..Default::default()
    };
    RegisterClassW(&tc);
    let t = WS_TABSTOP.0;
    // top bar: the brand, in semibold
    mk(h, "STATIC", "rusty-mstsc", 0, 48, 10, 200, 24, ID_BRAND);
    SendMessageW(ctl(h, ID_BRAND), WM_SETFONT, Some(WPARAM(ui_font(14, 600, "Segoe UI").0 as usize)), Some(LPARAM(1)));
    // sidebar: the five views from the top down, then the theme switch at the bottom
    for (k, (id, text)) in [(ID_VIEW_CONNECT, "Quick Connect"), (ID_VIEW_FAV, "Favorites"), (ID_VIEW_DEV, "Devices"), (ID_VIEW_CRED, "Credentials"), (ID_VIEW_GW, "Gateways")].into_iter().enumerate() {
        mk(h, "BUTTON", text, t | 0x0B, 8, 72 + 40 * k as i32, 204, 36, id);
    }
    mk(h, "BUTTON", "Settings", t | 0x0B, 8, 520, 204, 36, ID_VIEW_SET);
    mk(h, "BUTTON", "Switch to Dark Mode", t | 0x0B, 8, 560, 204, 32, ID_THEME);
    // heading and subtitle (the Quick Connect heading too)
    mk(h, "STATIC", "Quick Connect", 0, 244, 64, 472, 28, ID_HEAD);
    SendMessageW(ctl(h, ID_HEAD), WM_SETFONT, Some(WPARAM(ui_font(20, 600, "Segoe UI").0 as usize)), Some(LPARAM(1)));
    mk(h, "STATIC", "", 0x4000, 244, 94, 472, 18, ID_SUB); // SS_ENDELLIPSIS
    // toolbar: search (with a hint), sort, and Add Device
    mk(h, "Edit", "", t | 0x80, 244, 120, 182, 18, ID_SEARCH); // its frame is painted by the main window
    let cue = wide("Search devices...");
    SendMessageW(ctl(h, ID_SEARCH), 0x1501, Some(WPARAM(1)), Some(LPARAM(cue.as_ptr() as isize))); // EM_SETCUEBANNER
    let c = mk(h, "COMBOBOX", "", 3 | WS_VSCROLL.0 | t, 500, 120, 150, 120, ID_SORT);
    let sel = ST.with(|s| match s.borrow().sort_by { SortBy::Name => 0, SortBy::Time => 1 });
    SendMessageW(c, CB_SETITEMHEIGHT, Some(WPARAM(usize::MAX)), Some(LPARAM(sc(24) as isize)));
    combo_fill(c, &["Sort: Name", "Sort: Last Connected"], sel);
    mk(h, "BUTTON", "Add Device", t | 0x0B, 600, 120, 124, 28, ID_DEV_FAV);
    // the card grid
    mk(h, "RmTiles", "", WS_VSCROLL.0, 244, 156, 472, 300, ID_LIST);
    // single-device buttons, and the batch bar for two or more selected (both placed in layout_main)
    mk(h, "BUTTON", "Edit", t | 0x0B, 262, 620, 90, 26, ID_DEV_EDIT);
    mk(h, "BUTTON", "Delete", t | 0x0B, 358, 620, 90, 26, ID_DEV_DEL);
    mk(h, "STATIC", "", 0x1, 166, 422, 224, 18, ID_BATCH_LBL); // SS_CENTER
    mk(h, "BUTTON", "Connect", t | 0x0B, 166, 620, 90, 26, ID_BATCH_CONN);
    mk(h, "BUTTON", "Delete", t | 0x0B, 262, 620, 90, 26, ID_BATCH_DEL);
    mk(h, "BUTTON", "Clear", t | 0x0B, 358, 620, 110, 26, ID_BATCH_CLEAR);
    for id in LIST_UI.into_iter().chain(SINGLE_IDS).chain(BATCH_IDS) { let _ = ShowWindow(ctl(h, id), SW_HIDE); }
    layout_main(h);
}

// the main window: resizable and maximisable, with the first size as its minimum
fn main_style() -> WINDOW_STYLE {
    WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_THICKFRAME
}

// outer size of the first window (the smallest it may be dragged to)
unsafe fn main_min_size() -> (i32, i32) {
    let mut rc = RECT { left: 0, top: 0, right: sc(MAIN_W), bottom: sc(MAIN_H) };
    let _ = AdjustWindowRect(&mut rc, main_style(), false);
    (rc.right - rc.left, rc.bottom - rc.top)
}

// the window is laid out from the top bar and the sidebar: the content column starts after the sidebar
unsafe fn layout_main(h: HWND) {
    let mut rc = RECT::default();
    let _ = GetClientRect(h, &mut rc);
    let (cw, ch) = (rc.right - rc.left, rc.bottom - rc.top);
    let place = |id: isize, x: i32, y: i32, w: i32, hh: i32| { let _ = MoveWindow(ctl(h, id), x, y, w, hh, false); }; // painted once, at the end
    let cx = sc(CONTENT_X);
    let right = cw - sc(24);
    let cwid = (right - cx).max(sc(200));
    // top bar: the brand on the left, the GitHub link on the right
    place(ID_BRAND, sc(48), sc(10), sc(200), sc(24));
    place(ID_LINK, cw - sc(220), sc(12), sc(196), sc(20));
    // sidebar bottom: the theme switch
    place(ID_VIEW_SET, sc(8), ch - sc(88), sc(204), sc(36));
    place(ID_THEME, sc(8), ch - sc(48), sc(204), sc(36));
    set_text(h, ID_THEME, if DARK.with(|d| d.get()) { "Switch to Light Mode" } else { "Switch to Dark Mode" });
    // toolbar: search, sort and Add Device. They sit beside the heading; in a narrow window, under it
    let sorted = matches!(cur_view(), 1 | 2);
    let form = matches!(cur_view(), 0 | 5);
    let (add_w, sort_w) = (sc(124), if sorted { sc(164) } else { 0 });
    let saved = matches!(cur_view(), 3 | 4); // no search, no sorting
    let side = saved || cwid >= sc(700);
    let ty = if side { sc(74) } else { sc(120) };
    let find_w = if side { sc(210) } else { (cwid - add_w - sort_w - sc(16)).max(sc(120)) };
    let find_x = right - add_w - sc(8) - if sorted { sort_w + sc(8) } else { 0 } - find_w;
    place(ID_DEV_FAV, right - add_w, ty, add_w, sc(30));
    place(ID_SORT, right - add_w - sc(8) - sort_w, ty, sort_w, sc(120));
    place(ID_SEARCH, find_x + sc(32), ty + sc(6), find_w - sc(42), sc(18));
    let head_w = if saved { right - add_w - cx - sc(12) } else if side && !form { find_x - cx - sc(12) } else { cwid };
    place(ID_HEAD, cx, sc(64), head_w, sc(28));
    place(ID_SUB, cx, sc(94), head_w, sc(18));
    // the card grid fills the space down to the batch bar
    let top = if side { sc(120) } else { sc(158) };
    // 8 wider on both sides, so that the cards line up with the heading and the Add button
    place(ID_LIST, cx - sc(8), top, cwid + sc(16), ch - top - sc(if saved { 28 } else { 64 }));
    // the form of Quick Connect and Settings, or the drawer
    if drawer_open() { place_drawer(h); }
    else { let _ = MoveWindow(host_win(), sc(SIDE_W) + 1, sc(120), cw - sc(SIDE_W) - 1, ch - sc(120) - sc(26), false); }
    layout_form(h);
    // the batch bar and the single-device buttons sit centred under the grid
    let mid = cx + cwid / 2;
    let row = ch - sc(56);
    place(ID_BATCH_LBL, mid - sc(112), ch - sc(84), sc(224), sc(18));
    place(ID_BATCH_CONN, mid - sc(158), row, sc(110), sc(28));
    place(ID_BATCH_DEL, mid - sc(40), row, sc(100), sc(28));
    place(ID_BATCH_CLEAR, mid + sc(68), row, sc(90), sc(28));
    place(ID_DEV_EDIT, mid - sc(92), row, sc(90), sc(28));
    place(ID_DEV_DEL, mid + sc(2), row, sc(90), sc(28));
    place(ID_STATUS, cx, ch - sc(22), cwid, sc(18));
    repaint_tree(h); // moved controls leave their old places drawn: clear them
}

// the form changes hands: nothing is placed or painted until it has its new contents
unsafe fn quiet(work: impl FnOnce()) {
    let before = LENT.with(|l| l.replace(true));
    work();
    LENT.with(|l| l.set(before));
}

// opens a view: 0 Quick Connect, 1 favorites, 2 devices, 3 credentials, 4 gateways, 5 settings
unsafe fn set_view(h: HWND, v: u8) {
    EDIT_IDX.with(|e| e.set(None));
    // leaving the drawer or the Settings page: Quick Connect gets back what was on it
    let page = FORM_PAGE.with(|f| f.get());
    if page != PAGE_QUICK {
        if page == PAGE_SET { ST.with(|s| s.borrow_mut().defui = ui_string(h)); cfg_save(); }
        else { hide_drawer(h); }
        FORM_PAGE.with(|f| f.set(PAGE_QUICK));
        quiet(|| {
            clear_form(h);
            if let Some(d) = QUICK_KEEP.with(|k| k.borrow_mut().take()) { apply_device(h, &d); }
        });
        set_status(h, "");
    }
    if v == 5 {
        let keep = form_device(h);
        QUICK_KEEP.with(|k| *k.borrow_mut() = Some(keep));
        FORM_PAGE.with(|f| f.set(PAGE_SET));
        quiet(|| clear_form(h));
    }
    FORM_SCROLL.with(|s| s.set(0));
    apply_view(h, v);
}

// the form becomes Edit Device or Add Device; the caller fills it and then calls show_drawer
unsafe fn open_form(h: HWND, page: u8, edit: Option<usize>) {
    if !matches!(cur_view(), 1 | 2) { set_view(h, 2); }
    if FORM_PAGE.with(|f| f.get()) == PAGE_QUICK {
        let keep = form_device(h);
        QUICK_KEEP.with(|k| *k.borrow_mut() = Some(keep));
    }
    EDIT_BACK.with(|e| e.set(cur_view()));
    set_status(h, "");
    FORM_PAGE.with(|f| f.set(page));
    FORM_TAB.with(|t| t.set(0));
    EDIT_IDX.with(|e| e.set(edit));
}

unsafe fn apply_view(h: HWND, v: u8) {
    let from = ST.with(|s| std::mem::replace(&mut s.borrow_mut().view, v));
    if from != v { TILES.with(|t| { let mut t = t.borrow_mut(); t.sel.clear(); t.anchor = None; t.hover = None; t.scroll = 0; }); }
    let form = matches!(v, 0 | 5);
    for id in LIST_UI { let _ = ShowWindow(ctl(h, id), if form { SW_HIDE } else { SW_SHOW }); }
    for (i, id) in NAV.into_iter().enumerate() { let _ = EnableWindow(ctl(h, id), i != v as usize); } // the open view's button is off
    refresh_list(h);
    let _ = ShowWindow(host_win(), if form { SW_SHOW } else { SW_HIDE });
    layout_main(h);
}

// fill the tile grid for the current view, applying the search box
unsafe fn refresh_list(h: HWND) {
    let view = cur_view();
    // the search box is only on the device pages
    let q = if matches!(view, 3 | 4) { String::new() } else { text(h, ID_SEARCH).trim().to_lowercase() };
    let (heading, hint) = match view {
        0 => ("Quick Connect", "Start a session now without saving it, or change the display and redirection options below."),
        5 => ("Settings", "Defaults for new devices. Saved devices and Quick Connect keep their own settings."),
        1 => ("Favorite Devices", ""),
        3 => ("Saved Credentials", "Passwords are encrypted by Windows for your account"),
        4 => ("RD Gateways", "Gateway servers and logon methods your devices can share"),
        _ => ("Saved Devices", ""),
    };
    set_text(h, ID_HEAD, heading);
    let (shown, items): (Vec<usize>, Vec<Tile>) = ST.with(|s| {
        let s = s.borrow();
        let all: Vec<(usize, Tile)> = match view {
            3 => s.creds.iter().enumerate().map(|(i, c)| (i, Tile {
                title: c.name.clone(),
                sub: if c.user.is_empty() { "No user".to_string() } else { c.user.clone() },
                fav: false, heart: false, when: date_text(c.mtime), badges: vec![if c.pass.is_empty() { "Not saved".into() } else { "\u{2022}".repeat(8) }] })).collect(),
            4 => s.gws.iter().enumerate().map(|(i, g)| (i, Tile {
                title: g.name.clone(), sub: g.host.clone(), fav: false, heart: false, when: date_text(g.mtime),
                badges: vec![if g.logon == 4 { "Saved credential" } else { GW_LOGON[g.logon.clamp(0, 5) as usize] }.into(),
                    // with an access token the gateway is always used
                    if g.bypass && g.logon != 3 { "Bypass for local" } else { "Always use" }.into()] })).collect(),
            _ => shown_devices(&s, view).into_iter().map(|i| {
                let d = &s.devices[i];
                (i, Tile {
                    title: device_title(d),
                    sub: d.name.clone(),
                    fav: d.fav, heart: true, when: last_text(d.last), badges: device_badges(&s, d) })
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
        let n = t.items.len();
        t.sel.retain(|&r| r < n);
        if t.anchor.is_some_and(|a| a >= n) { t.anchor = None; }
    });
    let n = TILES.with(|t| t.borrow().items.len());
    let sub = if !matches!(view, 1 | 2) { hint.to_string() } else { format!("{n} {}", if n == 1 { "connection" } else { "connections" }) };
    set_text(h, ID_SUB, &sub);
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
    let list_mode = matches!(view, 1..=4);
    let devices = view == 1 || view == 2;
    let n = if list_mode { selected_rows(h).len() } else { 0 };
    let dev_single = devices && n < 2;
    let multi = devices && n >= 2;
    let show = |id: isize, on: bool| { let _ = ShowWindow(ctl(h, id), if on { SW_SHOW } else { SW_HIDE }); };
    // New / Add is always there in the device and saved lists (not while several are selected)
    show(ID_DEV_FAV, list_mode);
    set_text(h, ID_DEV_FAV, match view { 3 => "Add Credential", 4 => "Add Gateway", _ => "Add Device" });
    // saved credentials and gateways have these two on every row or card
    show(ID_DEV_EDIT, dev_single);
    show(ID_DEV_DEL, dev_single);
    show(ID_SEARCH, devices);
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
        c if (TN_ACT..TN_ACT + 4).contains(&c) => quick_action(h, (c - TN_ACT) as usize),
        _ => {}
    }
}

// a quick action on a card: devices take connect, edit, duplicate, delete (slots 0 to 3);
// saved credentials and gateways take edit and delete (slots 2 and 3)
unsafe fn quick_action(h: HWND, slot: usize) {
    match cur_view() {
        1 | 2 => match slot { 0 => list_connect(h), 1 => device_edit(h), 2 => dup_device(h), _ => list_delete(h) },
        3 | 4 => match slot { 2 => saved_edit(h), 3 => saved_delete(h), _ => {} },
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
unsafe fn refresh_form_combos(h: HWND) {
    let (creds, gws) = ST.with(|s| { let s = s.borrow(); (s.creds.clone(), s.gws.clone()) });
    let cid = FORM_CRED.with(|c| c.get());
    let gid = FORM_GW.with(|c| c.get());
    let cid = if cid == CRED_INLINE || creds.iter().any(|c| c.id == cid) { cid } else { 0 };
    let gid = if gid == GW_INLINE || gws.iter().any(|g| g.id == gid) { gid } else { 0 };
    FORM_CRED.with(|c| c.set(cid));
    FORM_GW.with(|c| c.set(gid));

    // the lists are filled again only when a saved credential or gateway changed; otherwise only the choice is set
    let kid = FORM_GWCRED.with(|c| c.get());
    let kid = if creds.iter().any(|c| c.id == kid) { kid } else { 0 };
    FORM_GWCRED.with(|c| c.set(kid));
    let key = format!("{}{:?}{:?}", drawer_open(), creds.iter().map(|c| (c.id, &c.name, &c.user)).collect::<Vec<_>>(), gws.iter().map(|g| (g.id, &g.name)).collect::<Vec<_>>());
    thread_local! { static FILLED: RefCell<String> = const { RefCell::new(String::new()) }; }
    if FILLED.with(|f| *f.borrow() == key) {
        let at = |id: u64| creds.iter().position(|c| c.id == id).map(|p| p as i32);
        let pick = |id: isize, i: i32| if csel(h, id) != i { set_csel(h, id, i) };
        pick(ID_USER, if cid == CRED_INLINE { 1 } else { at(cid).map_or(0, |p| p + 2) });
        pick(ID_GWSEL, if gid == GW_INLINE { 1 } else { gws.iter().position(|g| g.id == gid).map_or(0, |p| p as i32 + 2) });
        pick(ID_GWCRED, at(kid).map_or(0, |p| p + 1));
        sync_gw(h);
        layout_form(h);
        return;
    }
    FILLED.with(|f| *f.borrow_mut() = key);

    // Ask when required, user name and password, then the saved credentials, then Add new
    let mut citems = vec!["Ask when required".to_string(), "User name and password".to_string()];
    citems.extend(creds.iter().map(|c| c.name.clone()));
    citems.push("Add new credential...".to_string());
    let crefs: Vec<&str> = citems.iter().map(|s| s.as_str()).collect();
    let cs = if cid == CRED_INLINE { 1 } else { creds.iter().position(|c| c.id == cid).map_or(0, |p| p + 2) };
    SendMessageW(ctl(h, ID_USER), CB_RESETCONTENT, None, None);
    combo_fill(ctl(h, ID_USER), &crefs, cs);

    // None, then the gateway typed on the form, then the saved gateways, then Add new
    let mut gitems = vec![if drawer_open() { "No gateway" } else { "Do not use" }.to_string(), "Use these settings".to_string()];
    gitems.extend(gws.iter().map(|g| g.name.clone()));
    gitems.push("Add new gateway...".to_string());
    let grefs: Vec<&str> = gitems.iter().map(|s| s.as_str()).collect();
    let gs = if gid == GW_INLINE { 1 } else { gws.iter().position(|g| g.id == gid).map_or(0, |p| p + 2) };
    SendMessageW(ctl(h, ID_GWSEL), CB_RESETCONTENT, None, None);
    combo_fill(ctl(h, ID_GWSEL), &grefs, gs);
    // the saved credential for the inline gateway's logon method 4: none, then the saved credentials
    let mut kitems = vec!["Select a saved credential...".to_string()];
    kitems.extend(creds.iter().map(|c| format!("{} ({})", c.name, c.user)));
    let krefs: Vec<&str> = kitems.iter().map(|s| s.as_str()).collect();
    let ks = creds.iter().position(|c| c.id == kid).map_or(0, |p| p + 1);
    SendMessageW(ctl(h, ID_GWCRED), CB_RESETCONTENT, None, None);
    combo_fill(ctl(h, ID_GWCRED), &krefs, ks);
    sync_gw(h);
    layout_form(h);
}
// the gateway chosen on the form becomes the gateway for the next connection
unsafe fn sync_gw(h: HWND) {
    let gid = FORM_GW.with(|c| c.get());
    if gid == GW_INLINE {
        // the gateway typed on the form
        let host = text(h, ID_GWSRV).trim().to_string();
        let logon = csel(h, ID_GWLOGON).clamp(0, 5);
        let token = if logon == 3 { text(h, ID_GWTOK).trim().to_string() } else { String::new() };
        let login = match logon {
            4 => {
                // the saved credential picked on this form for the gateway
                let kid = FORM_GWCRED.with(|c| c.get());
                let (u, p) = ST.with(|s| s.borrow().creds.iter().find(|c| kid != 0 && c.id == kid)
                    .map(|c| (c.user.clone(), c.pass.clone())).unwrap_or_default());
                (host.clone(), u, p)
            }
            5 => (host.clone(), text(h, ID_GWUSER).trim().to_string(), text(h, ID_GWPASS)),
            _ => Default::default(),
        };
        GW_CRED.with(|c| *c.borrow_mut() = login);
        let bypass = checked(h, ID_GWBYPASS);
        ST.with(|s| {
            let mut s = s.borrow_mut();
            let share = s.gw.share;
            s.gw = GwCfg { mode: 1, host, logon, bypass, token, share };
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
    // a saved gateway brings its own bypass setting to the checkbox; without a gateway it is off
    set_check(h, ID_GWBYPASS, found.as_ref().is_some_and(|g| g.bypass));
    ST.with(|s| {
        let mut s = s.borrow_mut();
        let share = s.gw.share;
        s.gw = match &found {
            Some(g) => GwCfg { mode: 1, host: g.host.clone(), logon: g.logon, bypass: g.bypass, token: g.token.clone(), share },
            None => GwCfg { mode: 2, host: String::new(), logon: 0, bypass: false, token: String::new(), share },
        };
    });
}
// the saved credential for the inline gateway's logon method 4 changed: the gateway's login follows it
unsafe fn gw_cred_changed(h: HWND) {
    let i = csel(h, ID_GWCRED);
    let id = ST.with(|s| if i <= 0 { 0 } else { s.borrow().creds.get(i as usize - 1).map_or(0, |c| c.id) });
    FORM_GWCRED.with(|c| c.set(id));
    sync_gw(h);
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
    layout_form(h);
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
    // a typed-in gateway starts with bypass off, not with the setting of the saved gateway picked before
    if id == GW_INLINE && FORM_GW.with(|c| c.get()) != GW_INLINE { set_check(h, ID_GWBYPASS, false); }
    FORM_GW.with(|c| c.set(id));
    sync_gw(h);
    layout_form(h);
}


// the Save button: stores the connection as a device (the one being edited, or a new one)
unsafe fn save_connection(h: HWND, go: bool) {
    let server = text(h, ID_SERVER).trim().to_string();
    if server.is_empty() { set_status(h, "Enter the computer name"); let _ = SetFocus(Some(ctl(h, ID_SERVER))); return; }
    if let Some(m) = bad_name("computer", &server) { set_error(h, &m); return; }
    let (t0, d0) = (std::time::Instant::now(), DPAPI_MS.with(|m| m.get()));
    sync_gw(h);
    let gw = ST.with(|s| s.borrow().gw.clone());
    let user = form_cred(h).map(|c| c.user).unwrap_or_default();
    remember(h, &server, &user, if gw.mode == 1 { gw.host.trim() } else { "" }, true);
    let saved = EDIT_IDX.with(|e| e.get()).and_then(|i| ST.with(|s| s.borrow().devices.get(i).cloned()))
        .or_else(|| ST.with(|s| s.borrow().devices.iter().find(|d| same_device(d, &server, &user)).cloned()));
    // back to the list the drawer was opened from; a new device from Quick Connect is shown in Devices
    set_view(h, match EDIT_BACK.with(|e| e.get()) { 1 => 1, _ => 2 });
    let (ms, enc) = (t0.elapsed().as_millis(), DPAPI_MS.with(|m| m.get()) - d0);
    log_line(&format!("saved device {server}, {}{}", gateway_text(&gw), if ms > 500 { format!(" (slow: {ms} ms, of which {enc} ms waiting for Windows encryption)") } else { String::new() }));
    set_status(h, "Device saved");
    if go { if let Some(d) = saved { connect_device(h, &d); } }
}
// Quick Connect: Save as Device opens Add Device with everything typed so far
unsafe fn quick_save_as(h: HWND) {
    let d = form_device(h);
    open_form(h, PAGE_ADD, None);
    EDIT_BACK.with(|e| e.set(0)); // Cancel goes back to Quick Connect
    quiet(|| apply_device(h, &d));
    show_drawer(h, ID_FRIENDLY);
}

// Edit on a device: opens the connection form with all of the device's settings
unsafe fn device_edit(h: HWND) {
    let Some(i) = selected_device(h) else { set_status(h, "Select a device first"); return };
    edit_index(h, i);
}
// open device i on the General tab for editing
unsafe fn edit_index(h: HWND, i: usize) {
    let d = ST.with(|s| s.borrow().devices[i].clone());
    open_form(h, PAGE_EDIT, Some(i));
    quiet(|| apply_device(h, &d));
    show_drawer(h, ID_FRIENDLY);
}


// "2026-12-24 11:20", in local time; entries of old versions have no time
fn date_text(t: u64) -> String {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn FileTimeToSystemTime(ft: *const [u32; 2], st: *mut [u16; 8]) -> i32;
        fn SystemTimeToTzSpecificLocalTime(tz: *const c_void, utc: *const [u16; 8], local: *mut [u16; 8]) -> i32;
    }
    if t == 0 { return "Unknown".into(); }
    // a file time counts 100 ns steps from 1601
    let f = (t + 11_644_473_600).saturating_mul(10_000_000);
    let (mut u, mut l) = ([0u16; 8], [0u16; 8]);
    let ok = unsafe { FileTimeToSystemTime(&[f as u32, (f >> 32) as u32], &mut u) != 0 && SystemTimeToTzSpecificLocalTime(std::ptr::null(), &u, &mut l) != 0 };
    // year, month, weekday, day, hour, minute
    if ok { format!("{:04}-{:02}-{:02} {:02}:{:02}", l[0], l[1], l[3], l[4], l[5]) } else { "Unknown".into() }
}

// the gateway a device uses: the saved gateway's name, else its server name, else none
fn gateway_label(s: &State, d: &Device) -> String {
    if let Some(g) = s.gws.iter().find(|g| d.gwid != 0 && g.id == d.gwid) { return g.name.clone(); }
    if !d.gw.is_empty() { return d.gw.clone(); }
    "none".into()
}

// Save and Cancel show on the connection form

// New: an empty connection form on the General tab, focus on the server name
unsafe fn new_connection(h: HWND) {
    open_form(h, PAGE_ADD, None);
    quiet(|| clear_form(h));
    show_drawer(h, ID_FRIENDLY);
}

// empties the device fields: server, credential, gateway and the save checkbox
unsafe fn clear_form(h: HWND) {
    FORM_CRED.with(|c| c.set(0));
    FORM_GW.with(|c| c.set(0));
    GW_CRED.with(|c| *c.borrow_mut() = Default::default());
    set_text(h, ID_SERVER, "");
    set_text(h, ID_FRIENDLY, "");
    inline_fill(h, &Device::default());
    let defaults = DEFAULT_UI.with(|d| d.borrow().clone());
    if !defaults.is_empty() { ui_apply(h, &defaults); }
    // a new device starts with the settings chosen on the Settings page
    let own = ST.with(|s| s.borrow().defui.clone());
    if matches!(FORM_PAGE.with(|f| f.get()), PAGE_ADD | PAGE_SET) && !own.is_empty() { ui_apply(h, &own); }
    refresh_form_combos(h);
}

// Esc or Cancel while editing a device: back to the device list, nothing saved
// Esc closes the drawer without saving. Handled before IsDialogMessage: Windows would look for a control with
// the id of a Cancel button (2), which is the credential list here. An open drop-down list gets the key itself
unsafe fn esc_drawer(msg: &MSG, root: HWND) -> bool {
    let main = ST.with(|s| s.borrow().main);
    if msg.message != WM_KEYDOWN || msg.wParam.0 != VK_ESCAPE.0 as usize || !drawer_open() || (root != main && root != drawer_win()) { return false; }
    if class_is(msg.hwnd, "combobox") && SendMessageW(msg.hwnd, CB_GETDROPPEDSTATE, None, None).0 != 0 { return false; }
    edit_cancel(main);
    true
}
unsafe fn edit_cancel(h: HWND) {
    set_view(h, EDIT_BACK.with(|e| e.get()));
}


// a device's row title: the friendly name, or the computer name when there is none
fn device_title(d: &Device) -> String {
    if d.friendly.is_empty() { d.name.clone() } else { d.friendly.clone() }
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
    // the saved credential id (logon 4) and bypass (1 or 0) follow the older fields
    let kid = FORM_GWCRED.with(|c| c.get());
    let bypass = checked(h, ID_GWBYPASS) as i32;
    format!("{logon},{host},{user},{pass},{tok},{kid},{bypass}")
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
    // older device entries have no saved-credential or bypass fields: no credential, bypass off
    FORM_GWCRED.with(|c| c.set(gf(5).parse().unwrap_or(0)));
    set_check(h, ID_GWBYPASS, gf(6) == "1");
}