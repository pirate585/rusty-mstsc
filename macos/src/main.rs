// rusty-mstsc for macOS: egui GUI + FreeRDP (sdl-freerdp) backend.
// FreeRDP speaks MS-TSGU natively, incl. RD Gateway access token (PAA): /gateway:...,access-token:<TOKEN>
// Secrets go to FreeRDP via /args-from:stdin (not visible in `ps`) and to the macOS Keychain (never to disk).
mod ui; // the look and every screen
use eframe::egui::{self, Color32, FontId, RichText};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use chrono::TimeZone;

const VERSION: &str = env!("CARGO_PKG_VERSION");
// the 256 px app icon as raw RGBA: used for the logo in the top bar and the window icon
const ICON_RGBA: &[u8] = include_bytes!("../assets/icon-256.rgba");
const GITHUB_URL: &str = "https://github.com/pirate585/rusty-mstsc";
const DEFAULT_UPDATE_SRC: &str = "pirate585/rusty-mstsc";
// credentials and gateways (with their passwords/tokens) live in ONE Keychain item, so macOS asks for access once
const KC_SVC: &str = "rusty-mstsc";
const KC_ACCT: &str = "secrets";
const KC_RDP_OLD: &str = "rusty-mstsc-rdp"; // pre-vault items, migrated on first run
const KC_GW_OLD: &str = "rusty-mstsc-gateway";
const SEP: char = '\u{1f}';

const RES: [(u32, u32); 8] = [(640, 480), (800, 600), (1024, 768), (1280, 720), (1280, 1024), (1366, 768), (1600, 900), (1920, 1080)];
const BPP: [u32; 4] = [15, 16, 24, 32];
const AUDIO: [&str; 3] = ["Play on this computer", "Play on remote computer", "Do not play"];
const KEYB: [&str; 3] = ["On the local computer", "On the remote computer", "Only when using the full screen"];
const PERF: [&str; 7] = [
    "Detect connection quality automatically", "Modem (56 kbps)", "Low-speed broadband (256 kbps - 2 Mbps)",
    "Satellite (2 Mbps - 16 Mbps with high latency)", "High-speed broadband (2 Mbps - 10 Mbps)",
    "WAN (10 Mbps or higher with high latency)", "LAN (10 Mbps or higher)",
];
const NETNAME: [&str; 7] = ["auto", "modem", "broadband-low", "broadband", "broadband-high", "wan", "lan"];
// bg, font smoothing, composition, drag, menu anim, themes
const PRESETS: [[bool; 6]; 7] = [
    [true; 6], [false; 6], [false, true, false, false, false, false], [false, true, true, false, false, true],
    [false, true, true, true, false, true], [true; 6], [true; 6],
];
const FEATS: [&str; 6] = ["Desktop background", "Font smoothing", "Desktop composition", "Show window contents while dragging", "Menu and window animation", "Visual styles"];
const FEAT_FLAG: [&str; 6] = ["wallpaper", "fonts", "aero", "window-drag", "menu-anims", "themes"];
const AUTH: [&str; 3] = ["Connect and don't warn me", "Do not connect", "Warn me"];
// gateway logon methods: 0 ask at connect, 1 user+password typed in, 2 access token, 3 a saved credential
const LOGON: [&str; 4] = ["Allow me to select later", "User name and password", "Gateway Access Token", "Saved credential"];
const CREDSRC: [i32; 4] = [4, 0, 5, 0]; // .rdp gatewaycredentialssource

#[derive(Clone, Copy, PartialEq)]
enum Section { Quick, Favorites, Devices, Credentials, Gateways, Settings }

#[derive(Clone, Copy, PartialEq)]
enum Tab { Display, Resources, Experience, Advanced }

#[derive(Clone, Copy, PartialEq)]
enum Del { Host(usize), Cred(u64), Gw(u64) }

// a saved login (secret: password, kept in the Keychain vault)
#[derive(Clone, Default)]
struct Cred { id: u64, name: String, user: String, pass: String, modified: i64 }

// a saved RD Gateway (secrets: password, access token; kept in the Keychain vault)
#[derive(Clone, Default)]
struct Gateway {
    id: u64, name: String, host: String, logon: usize, bypass: bool,
    user: String, pass: String, token: String,
    cred: Option<u64>, // logon 3: the saved credential this gateway uses
    modified: i64,
}

fn now_ts() -> i64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) }
fn fmt_ts(ts: i64) -> String {
    if ts <= 0 { return "-".into(); }
    chrono::Local.timestamp_opt(ts, 0).single().map(|d| d.format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default()
}

// one RDP entry = one "device" in the list, with its own display/device settings
#[derive(Clone)]
struct Host {
    name: String, friendly: String, cred: Option<u64>, gw: Option<u64>, fav: bool,
    res: u32, multimon: bool, color: usize, bar: bool,
    audio: usize, keyb: usize, printers: bool, clipboard: bool, drives: bool, smart: bool,
    perf: usize, feats: [bool; 6], bmp: bool, recon: bool, auth: usize, admin: bool,
    last_connected: i64,
    dynres: bool, // a fixed-size session follows the size of its window
}

#[derive(Clone, Copy, PartialEq)]
enum SortBy { Name, Time, Manual }
impl SortBy {
    fn label(self) -> &'static str {
        match self { SortBy::Name => "Device name", SortBy::Time => "Last connected", SortBy::Manual => "Manual" }
    }
    fn code(self) -> &'static str {
        match self { SortBy::Name => "name", SortBy::Time => "time", SortBy::Manual => "manual" }
    }
    fn from_code(s: &str) -> SortBy {
        match s { "time" => SortBy::Time, "manual" => SortBy::Manual, _ => SortBy::Name }
    }
}

impl Default for Host {
    fn default() -> Self {
        Host {
            name: String::new(), friendly: String::new(), cred: None, gw: None, fav: false,
            res: 8, multimon: false, color: 3, bar: true, audio: 0, keyb: 2, printers: true, clipboard: true,
            drives: false, smart: false, perf: 0, feats: PRESETS[0], bmp: true, recon: true, auth: 2, admin: false,
            last_connected: 0, dynres: true,
        }
    }
}

fn bit(x: bool) -> &'static str { if x { "1" } else { "0" } }
fn opt_id(o: Option<u64>) -> String { o.map_or("-".to_string(), |v| v.to_string()) }

impl Host {
    // one line in config.txt; fields separated by SEP
    fn to_line(&self) -> String {
        let feats: String = self.feats.iter().map(|&f| if f { '1' } else { '0' }).collect();
        let fields: Vec<String> = vec![
            self.name.clone(), self.friendly.clone(), opt_id(self.cred), opt_id(self.gw), bit(self.fav).into(),
            self.res.to_string(), bit(self.multimon).into(), self.color.to_string(), bit(self.bar).into(),
            self.audio.to_string(), self.keyb.to_string(), bit(self.printers).into(), bit(self.clipboard).into(),
            bit(self.drives).into(), bit(self.smart).into(), self.perf.to_string(), feats,
            bit(self.bmp).into(), bit(self.recon).into(), self.auth.to_string(), bit(self.admin).into(), self.last_connected.to_string(),
            bit(self.dynres).into(),
        ];
        let sep = SEP.to_string();
        fields.join(sep.as_str())
    }
    fn from_line(l: &str) -> Option<Host> {
        let h = Host::parse_fields(l);
        if h.name.is_empty() { None } else { Some(h) }
    }
    fn parse_fields(l: &str) -> Host {
        let f: Vec<&str> = l.split(SEP).collect();
        let g = |i: usize| f.get(i).copied().unwrap_or("");
        let num = |i: usize, d: usize| g(i).parse::<usize>().unwrap_or(d);
        let flag = |i: usize| g(i) == "1";
        let link = |i: usize| g(i).parse::<u64>().ok();
        let name = g(0).trim().to_string();
        let mut feats = PRESETS[0];
        for (k, c) in g(16).chars().take(6).enumerate() { feats[k] = c == '1'; }
        Host {
            name, friendly: g(1).to_string(), cred: link(2), gw: link(3), fav: flag(4),
            res: num(5, 8).min(8) as u32, multimon: flag(6), color: num(7, 3).min(3), bar: flag(8),
            audio: num(9, 0).min(2), keyb: num(10, 2).min(2), printers: flag(11), clipboard: flag(12),
            drives: flag(13), smart: flag(14), perf: num(15, 0).min(6), feats, bmp: flag(17), recon: flag(18),
            auth: num(19, 2).min(2), admin: flag(20),
            last_connected: g(21).parse::<i64>().unwrap_or(0),
            dynres: g(22) != "0", // on for entries saved before this setting existed
        }
    }
}

// the device editor; new_cred/new_gw: a credential/gateway typed in there, saved together with the device
struct HostEdit { idx: Option<usize>, h: Host, tab: Tab, new_cred: bool, user: String, pass: String, new_gw: bool, gw: Gateway }
impl HostEdit {
    fn new(idx: Option<usize>, h: Host) -> Self {
        HostEdit { idx, h, tab: Tab::Display, new_cred: false, user: String::new(), pass: String::new(), new_gw: false, gw: Gateway::default() }
    }
}
#[derive(Clone, Copy, PartialEq, Default)]
enum QuickGw { #[default] None, Saved(u64), Manual }
// session: Quick Connect's own display and redirection settings, separate from the defaults for new devices
struct Quick { server: String, user: String, pass: String, gw: QuickGw, manual: Gateway, session: Host, tab: Tab }
struct CredEdit { id: Option<u64>, c: Cred }
struct GwEdit { id: Option<u64>, g: Gateway }

// idx: the saved device; None for Quick Connect
struct CredPrompt { host: Host, idx: Option<usize>, gw: Option<Gateway>, user: String, pass: String, need_gw: bool, gw_user: String, gw_pass: String, save: bool }

impl CredPrompt {
    fn ready(&self) -> bool {
        let gw = !self.need_gw || (!self.gw_user.is_empty() && !self.gw_pass.is_empty() && !self.gw_user.contains(',') && !self.gw_pass.contains(','));
        !self.user.trim().is_empty() && !self.pass.is_empty() && gw
    }
}

// data from the old config/Keychain layout, converted once by migrate()
#[derive(Default)]
struct Legacy {
    hist: Vec<(String, String, String)>,        // server, user, gateway host
    gw: Option<(String, usize, bool, String)>,  // gateway host, logon, bypass, user
    gw_secret: Option<(String, String)>,        // token, password
    rdp: Vec<(String, String, String)>,         // host, user, password
    old_items: Vec<(&'static str, String)>,     // pre-vault Keychain items, deleted after migration
}

struct Session { child: Child, server: String, user: String, log: PathBuf, front_until: Option<Instant>, started: Instant, killed: bool, title: String, key: Option<HostKey>, gw: Option<(String, usize)>,
    shown_at: Option<Instant>, // when the remote desktop appeared
    hidden: bool }             // the user closed the Connecting dialog
impl Session {
    fn in_overlay(&self) -> bool {
        !self.hidden && !self.killed && match self.shown_at {
            Some(t) => t.elapsed() < Duration::from_millis(900),
            None => self.started.elapsed() < Duration::from_secs(45), // stay out of the way if the start is not noticed
        }
    }
}

struct App {
    section: Section,
    search: String,
    selected: Option<usize>,
    hosts: Vec<Host>,
    creds: Vec<Cred>,
    gws: Vec<Gateway>,
    edit_host: Option<HostEdit>,
    edit_cred: Option<CredEdit>,
    edit_gw: Option<GwEdit>,
    confirm_del: Option<Del>,
    cred_prompt: Option<CredPrompt>,
    status: String,
    freerdp: String,
    update_src: String,
    loglevel: String,
    upd: Arc<Mutex<Option<Update>>>,
    upd_prompt: Option<Update>,
    upd_result: Arc<Mutex<Option<Result<PathBuf, String>>>>,
    upd_busy: bool,
    upd_manual: bool,
    sessions: Vec<Session>,
    last_log: PathBuf,
    vault_saved: String,
    vault_locked: bool, // Keychain read failed: never overwrite the item
    sort_by: SortBy,
    sort_desc: bool,
    shown_order: Vec<usize>, // devices in the order they are listed (used by Move up / Move down)
    multi: std::collections::BTreeSet<usize>, // every selected device (the Devices tab's selection)
    confirm_batch: Option<Vec<usize>>,
    band_origin: Option<egui::Pos2>, // start of a drag-to-select rectangle
    band_active: bool,
    band_empty: bool, // the drag started on empty space, so a plain click there clears the selection
    problems: Vec<Problem>,    // messages waiting to be shown as a dialog
    explained: Arc<Mutex<Vec<Option<Problem>>>>, // results of explain() threads
    checking: usize,           // explain() threads still running
    show_sessions: bool,
    quick: Quick,
    tab: Tab,                  // open tab in Settings
    theme: Option<bool>,       // the user's choice: dark or light; None = follow macOS
    dark: bool,                // what is shown now
    defaults_dirty: bool,
    toast: Option<(String, Instant)>,
    defaults: Host,            // settings for new devices (saved in config.txt)
    logo: Option<egui::TextureHandle>, // the app icon shown in the top bar
}

// macOS only lets the ACTIVE app hand focus to another app. sdl-freerdp is a background child, so its
// certificate popup opened behind us. We are the active app, so we activate the child ourselves.
#[cfg(target_os = "macos")]
mod front {
    use std::ffi::{c_char, c_void};
    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(name: *const c_char) -> *mut c_void;
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
    }
    type Id = *mut c_void;
    unsafe fn sel(s: &'static [u8]) -> Id { sel_registerName(s.as_ptr() as *const c_char) }
    // true once the child process is the frontmost app
    pub fn activate(pid: u32) -> bool {
        unsafe {
            let send = objc_msgSend as unsafe extern "C" fn();
            let cls = objc_getClass(b"NSRunningApplication\0".as_ptr() as *const c_char);
            if cls.is_null() { return false; }
            let by_pid: unsafe extern "C" fn(Id, Id, i32) -> Id = std::mem::transmute(send);
            let app = by_pid(cls, sel(b"runningApplicationWithProcessIdentifier:\0"), pid as i32);
            if app.is_null() { return false; } // child has not registered with the window server yet
            let get_bool: unsafe extern "C" fn(Id, Id) -> bool = std::mem::transmute(send);
            if get_bool(app, sel(b"isActive\0")) { return true; }
            let act: unsafe extern "C" fn(Id, Id, usize) -> bool = std::mem::transmute(send);
            act(app, sel(b"activateWithOptions:\0"), 3); // all windows | ignoring other apps
            false // re-check on the next tick
        }
    }
}
#[cfg(not(target_os = "macos"))]
mod front { pub fn activate(_pid: u32) -> bool { true } }

// ---------- helpers ----------
fn cfg_path() -> PathBuf {
    let d = dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("rusty-mstsc");
    let _ = std::fs::create_dir_all(&d);
    d.join("config.txt")
}
// Ok(None) = no such item; Err = access denied / keychain error (must not be treated as "empty")
fn kc_read(svc: &str, acct: &str) -> Result<Option<String>, ()> {
    match keyring::Entry::new(svc, acct).and_then(|e| e.get_password()) {
        Ok(v) => Ok(Some(v)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(()),
    }
}
fn kc_set(svc: &str, acct: &str, v: &str) -> bool { keyring::Entry::new(svc, acct).and_then(|e| e.set_password(v)).is_ok() }
// owner-only file (0600): config and logs name hosts and users, so other accounts on the Mac must not read them
fn private_file(p: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600));
}
fn kc_del(svc: &str, acct: &str) { if let Ok(e) = keyring::Entry::new(svc, acct) { let _ = e.delete_credential(); } }
fn host_of(server: &str) -> String {
    let h = server.trim();
    if h.matches(':').count() == 1 { h.split(':').next().unwrap_or(h).to_string() } else { h.to_string() }
}
// names and secrets must not break the one-line-per-record storage format
fn clean(s: &str) -> String {
    s.chars().map(|c| if c == SEP || c == '\n' || c == '\r' { ' ' } else { c }).collect()
}
// ---------- logs ----------
// ~/Library/Logs/rusty-mstsc/rusty-mstsc-<date>.log holds everything of that day: one line per event, and one block
// per session. While a session runs, FreeRDP writes to a file of its own in "active"; when it ends, that file is
// added to the day's log as one block. So sessions that run at the same time do not mix.
const LOG_DAYS: u64 = 7;
fn log_dir() -> PathBuf {
    let d = dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")).join("Library/Logs/rusty-mstsc");
    let _ = std::fs::create_dir_all(&d);
    d
}
fn day_log() -> PathBuf { log_dir().join(format!("rusty-mstsc-{}.log", chrono::Local::now().format("%Y-%m-%d"))) }
// the running session's own file; its name is the session's number, e.g. 20261227-143005
fn session_file() -> PathBuf {
    let d = log_dir().join("active");
    let _ = std::fs::create_dir_all(&d);
    let id = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    (1..).map(|n| d.join(if n == 1 { format!("{}.log", id) } else { format!("{}-{}.log", id, n) })).find(|p| !p.exists()).unwrap()
}
fn session_id(p: &std::path::Path) -> String { p.file_stem().unwrap_or_default().to_string_lossy().into_owned() }
fn log_append(p: &std::path::Path, text: &str) {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _g = ONE_AT_A_TIME.lock();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        private_file(p);
        let _ = f.write_all(text.as_bytes());
    }
}
// passwords and tokens must never be passed to this
fn app_log(msg: &str) {
    log_append(&day_log(), &format!("[{}] {}\n", chrono::Local::now().format("%H:%M:%S"), msg.replace('\n', " | ")));
}
fn file_session(p: &std::path::Path, foot: &str) {
    let Ok(b) = std::fs::read(p) else { return };
    let (id, bar) = (session_id(p), "=".repeat(24));
    log_append(&day_log(), &format!("\n{bar} SESSION {id} {bar}\n{}\n\n{foot}{bar} END OF SESSION {id} {bar}\n\n", String::from_utf8_lossy(&b).trim_end()));
    let _ = std::fs::remove_file(p);
}
// sessions that were still running when the app was closed: add them now, unless FreeRDP is still writing
fn file_leftovers() {
    let Ok(rd) = std::fs::read_dir(log_dir().join("active")) else { return };
    let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "log")).collect();
    v.sort();
    for p in v {
        let busy = Command::new("lsof").arg("-t").arg(&p).output().is_ok_and(|o| !o.stdout.is_empty());
        if !busy { file_session(&p, "rusty-mstsc was closed before this session ended.\n"); }
    }
}
// delete logs not written to for LOG_DAYS days
fn purge_logs(dir: &std::path::Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().map_or(true, |x| x != "log") { continue; }
        let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
        let old = m.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|d| d > Duration::from_secs(LOG_DAYS * 86400));
        if m.is_file() && old { let _ = std::fs::remove_file(&p); }
    }
}
fn newest_log() -> PathBuf {
    std::fs::read_dir(log_dir()).ok().into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "log"))
        .max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok()).unwrap_or_default()
}
fn os_version() -> &'static str {
    static V: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    V.get_or_init(|| Command::new("sw_vers").arg("-productVersion").output().ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_else(|| "?".into()))
}
// the FreeRDP options for the log, with passwords and tokens left out
fn redact(args: &[String]) -> String {
    args.iter().map(|a| {
        if a.starts_with("/p:") { return "/p:***".to_string(); }
        if a.starts_with("/gateway:") {
            let cut = [",u:", ",p:", ",access-token:"].iter().filter_map(|k| a.find(k)).min();
            return cut.map_or(a.clone(), |i| format!("{},***", &a[..i]));
        }
        a.clone()
    }).collect::<Vec<_>>().join(" ")
}

// ---------- why did a connection fail? ----------
#[derive(Clone, PartialEq, Debug)]
enum Net { Open, NotFound, Refused, NoReply, NoRoute }

// "pc", "pc:3390", "[::1]:3390"
fn split_port(s: &str, default: u16) -> (String, u16) {
    let s = s.trim();
    if let Some((h, rest)) = s.strip_prefix('[').and_then(|r| r.split_once(']')) {
        return (h.to_string(), rest.trim_start_matches(':').parse().unwrap_or(default));
    }
    if s.matches(':').count() == 1 {
        if let Some((h, p)) = s.split_once(':') { return (h.to_string(), p.parse().unwrap_or(default)); }
    }
    (s.to_string(), default)
}
// look the name up and open a TCP connection (nothing is sent). Can take seconds: call it from a thread.
fn probe(host: &str, port: u16) -> (Net, String) {
    use std::net::{TcpStream, ToSocketAddrs};
    let addrs: Vec<_> = match (host, port).to_socket_addrs() {
        Ok(a) => a.take(4).collect(),
        Err(e) => return (Net::NotFound, format!("name lookup failed: {}", e)),
    };
    let (mut net, mut note) = (Net::NotFound, vec![]);
    for a in addrs {
        let t = Instant::now();
        match TcpStream::connect_timeout(&a, Duration::from_secs(5)) {
            Ok(_) => { note.push(format!("{} open ({} ms)", a, t.elapsed().as_millis())); return (Net::Open, note.join("; ")); }
            Err(e) => {
                let n = match e.kind() {
                    std::io::ErrorKind::ConnectionRefused => Net::Refused,
                    std::io::ErrorKind::HostUnreachable | std::io::ErrorKind::NetworkUnreachable => Net::NoRoute,
                    _ => Net::NoReply,
                };
                note.push(format!("{} {}", a, e));
                if net != Net::Refused { net = n; } // a refusal says the most
            }
        }
    }
    (net, note.join("; "))
}

struct Facts<'a> {
    exit: Option<i32>, // FreeRDP's exit code; None = crashed or killed
    log: &'a str,
    server: &'a str,
    gw: Option<(&'a str, usize)>, // gateway server, logon method
    net: Option<Net>,             // result of probe(), once it has run
}
enum Verdict { Quiet, NeedProbe { gateway: bool }, Problem { lost: bool, text: String, hint: String, retry: bool } }

// Exit codes and log texts are those of the bundled FreeRDP 3.16 (client/SDL/SDL3/sdl_freerdp.cpp).
// A refused connection can show up there as a TLS or transport error, so network causes are decided by probe().
// logged when the user closes the session window (added by build-app.sh) or uses FreeRDP's disconnect key
const CLOSED_BY_USER: [&str; 2] = ["rusty-mstsc: session window closed by the user", "pressed, disconnecting RDP session"];
const DESKTOP_SHOWN: &str = "Local framebuffer format"; // logged when the remote desktop is first drawn
fn has(hay: &[u8], needle: &[u8]) -> bool { hay.windows(needle.len()).any(|w| w == needle) }
fn diagnose(f: &Facts) -> Verdict {
    let log = f.log;
    let lost = log.contains(DESKTOP_SHOWN);
    let problem = |text: String, hint: &str, retry: bool| Verdict::Problem { lost, text, hint: hint.into(), retry };
    let last_word = |key: &str| log.rfind(key).map(|i| {
        let s = &log[i..];
        s[..s.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(s.len())].to_string()
    }).unwrap_or_default();
    let pc = format!("PC \"{}\"", split_port(f.server, 0).0);
    let gw = f.gw.map(|(h, _)| format!("Gateway \"{}\"", split_port(h, 0).0)).unwrap_or_default();

    // the session ended normally, or the user closed it
    if CLOSED_BY_USER.iter().any(|t| log.contains(t)) { return Verdict::Quiet; } // the exit code would say "connection lost"
    let info = last_word("ERRINFO_");
    match f.exit {
        None => return problem("The remote desktop window stopped unexpectedly.".into(), "Open the log for details.", true),
        Some(0 | 1 | 2 | 11) => return Verdict::Quiet,
        Some(145) if !log.contains("freerdp_tcp_connect_multi") => return Verdict::Quiet,
        Some(12..=32 | 128) => return problem("FreeRDP did not accept this device's settings.".into(), "Check the device under Configure. The log has the details.", false),
        Some(136) => return problem("FreeRDP could not prepare the session on this Mac.".into(), "Check the Display and Devices settings under Configure. The log has the details.", true),
        _ => {}
    }
    if info.ends_with("_BY_USER") { return Verdict::Quiet; }

    // the server said why it ended or refused the session
    let known = match info.as_str() {
        "ERRINFO_DISCONNECTED_BY_OTHER_CONNECTION" => Some(("Your account connected to this PC from somewhere else.", "Only one connection per session is allowed.")),
        "ERRINFO_IDLE_TIMEOUT" => Some(("The session was idle for too long and the PC ended it.", "Connect again to continue.")),
        "ERRINFO_LOGON_TIMEOUT" => Some(("The session reached its time limit.", "Connect again to continue.")),
        "ERRINFO_RPC_INITIATED_DISCONNECT" | "ERRINFO_RPC_INITIATED_LOGOFF" => Some(("The session was ended by an administrator or another program on the PC.", "")),
        "ERRINFO_SERVER_DENIED_CONNECTION" => Some(("The PC refused the session.", "Ask the administrator whether new connections are allowed.")),
        "ERRINFO_SERVER_INSUFFICIENT_PRIVILEGES" => Some(("This account is not allowed to use Remote Desktop on the PC.", "Ask the administrator to add it to Remote Desktop Users.")),
        "ERRINFO_SERVER_FRESH_CREDENTIALS_REQUIRED" => Some(("The PC does not accept saved credentials.", "Ask the administrator about its sign-in policy.")),
        "ERRINFO_OUT_OF_MEMORY" => Some(("The PC is out of memory.", "Try again later.")),
        _ if info.starts_with("ERRINFO_LICENSE_") => Some(("The PC has a Remote Desktop licensing problem.", "Ask the administrator to check the licence server.")),
        _ => None,
    };
    if let Some((t, h)) = known { return problem(t.into(), h, true); }

    // "[nego_connect]: Failed to connect" = no connection to the PC yet, so with a gateway the gateway step failed
    let at_gw = f.gw.is_some() && !lost && log.contains("[nego_connect]: Failed to connect");
    if f.gw.is_some() {
        let known = match last_word("E_PROXY_").as_str() {
            "E_PROXY_TS_CONNECTFAILED" => Some((format!("{} works, but it cannot reach {}.", gw, pc), "Check the PC name, and that the PC is on.", true)),
            "E_PROXY_NAP_ACCESSDENIED" => Some((format!("{} does not allow this account to connect.", gw), "Ask the gateway administrator for access.", false)),
            "E_PROXY_RAP_ACCESSDENIED" => Some((format!("{} does not allow this account to reach {}.", gw, pc), "Ask the gateway administrator for access.", false)),
            "E_PROXY_COOKIE_AUTHENTICATION_ACCESS_DENIED" | "E_PROXY_COOKIE_BADPACKET" =>
                Some((format!("{} rejected the access token.", gw), "It may have expired. Update it under Gateways.", false)),
            "E_PROXY_MAXCONNECTIONSREACHED" => Some((format!("{} has reached its connection limit.", gw), "Try again later.", true)),
            "E_PROXY_SESSIONTIMEOUT" => Some((format!("{} ended the session because its time limit was reached.", gw), "Connect again to continue.", true)),
            "E_PROXY_QUARANTINE_ACCESSDENIED" => Some((format!("{} blocked this computer because of its security policy.", gw), "Ask the gateway administrator.", false)),
            _ => None,
        };
        if let Some((t, h, r)) = known { return problem(t, h, r); }
    }

    // sign-in
    let code = f.exit.unwrap_or(0);
    if at_gw {
        let http = log.lines().rev().find(|l| l.contains("HTTP status: HTTP_STATUS_"))
            .and_then(|l| l.rsplit_once('[')).and_then(|(_, n)| n.trim_end().trim_end_matches(']').parse::<u32>().ok()).unwrap_or(0);
        if matches!(code, 132 | 134 | 154 | 155) || http == 401 {
            return if f.gw.is_some_and(|(_, logon)| logon == 2) {
                problem(format!("{} rejected the access token.", gw), "It may have expired. Update it under Gateways.", false)
            } else {
                problem(format!("{} rejected the user name or password.", gw), "Check the logon settings under Gateways.", false)
            };
        }
        if http >= 500 {
            return problem(format!("{} is reachable but has a problem (HTTP {}).", gw, http), "Try again later, or tell the gateway administrator.", true);
        }
        if http >= 400 || log.contains("RD Gateway does not support HTTP transport") {
            return problem(format!("{} answered, but not as a Remote Desktop gateway.", gw), "Check the server name and port under Gateways.", false);
        }
    }
    let login = match code {
        132 | 134 | 154 => Some((format!("{} rejected the user name or password.", pc), "Check the credential for this device.")),
        135 => Some(("The account is locked.".into(), "Wait a while, or ask the administrator to unlock it.")),
        144 | 155 | 158 => Some((format!("This account is not allowed to sign in to {}.", pc), "Ask the administrator for Remote Desktop access.")),
        148 | 152 => Some(("The password has probably expired.".into(), "Change it, then update the credential.")),
        149 => Some(("The password must be changed before you can sign in.".into(), "Change it, then update the credential.")),
        150 => Some(("No domain controller could be reached to check the sign-in.".into(), "Check your VPN connection.")),
        151 | 153 => Some(("The account is disabled.".into(), "Ask the administrator.")),
        156 => Some(("An account restriction blocks this sign-in.".into(), "The account may have no password or limited sign-in hours.")),
        157 => Some(("The account has expired.".into(), "Ask the administrator.")),
        159 => Some(("The user name or password is missing.".into(), "Check the credential for this device.")),
        _ => None,
    };
    if let Some((t, h)) = login { return problem(t, h, false); }

    let who = if at_gw { &gw } else { &pc };
    if !lost && log.contains("certificate not trusted, aborting") {
        return problem(format!("The certificate of {} is not trusted.", who), "Check the server name, or change \"If server authentication fails\" under Configure.", false);
    }
    if f.gw.is_some() && !at_gw && !lost {
        return problem(format!("The gateway connected, but {} closed the connection.", pc), "Check that Remote Desktop is turned on there.", true);
    }

    // network
    let Some(net) = &f.net else { return Verdict::NeedProbe { gateway: f.gw.is_some() } };
    let who = if f.gw.is_some() { &gw } else { &pc };
    let port = match f.gw { Some((h, _)) => split_port(h, 443).1, None => split_port(f.server, 3389).1 };
    match net {
        Net::NotFound => problem(format!("{} was not found.", who), "Check the name, and that your VPN or private access is connected.", true),
        Net::NoRoute => problem(format!("There is no network path to {}.", who), "Check your network and VPN connection.", true),
        Net::NoReply => problem(format!("{} did not respond on port {}.", who, port), "It may be off or behind a firewall, or your VPN may be disconnected.", true),
        Net::Refused => problem(format!("{} refused the connection on port {}.", who, port),
            if f.gw.is_some() { "The gateway service may be stopped, or the port is wrong." } else { "Remote Desktop may be turned off there, or the port is wrong." }, true),
        Net::Open if lost => problem("The connection was lost.".into(), "The network may have been interrupted. You can connect again.", true),
        Net::Open if matches!(code, 139 | 140) => problem(format!("{} was not found, but it is reachable now.", who), "Try again.", true),
        Net::Open => problem(format!("{} accepted the connection, then dropped it.", who),
            if f.gw.is_some() { "The gateway behind your VPN or proxy may be down, or this is not a Remote Desktop gateway." } else { "Check that Remote Desktop is turned on there." }, true),
    }
}

// one message for the user; shown as a dialog, oldest first
#[derive(Clone, PartialEq)]
struct Problem { title: String, text: String, hint: String, log: Option<PathBuf>, retry: Option<HostKey> }
type HostKey = (String, String, Option<u64>, Option<u64>); // name, friendly name, credential, gateway
fn host_key(h: &Host) -> HostKey { (h.name.clone(), h.friendly.clone(), h.cred, h.gw) }

// what is needed to explain a finished session (runs in a thread: the network check can take seconds)
struct Ended { exit: Option<i32>, exit_text: String, server: String, title: String, gw: Option<(String, usize)>, log: PathBuf, key: Option<HostKey>, secs: String }
fn explain(e: Ended) -> Option<Problem> {
    let text = String::from_utf8_lossy(&std::fs::read(&e.log).unwrap_or_default()).into_owned();
    let mut f = Facts { exit: e.exit, log: &text, server: &e.server, gw: e.gw.as_ref().map(|(h, l)| (h.as_str(), *l)), net: None };
    let mut v = diagnose(&f);
    let mut foot = format!("Ended: {} after {}, {}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), e.secs, e.exit_text);
    if let Verdict::NeedProbe { gateway } = v {
        let (what, (h, p)) = match (&e.gw, gateway) { (Some((g, _)), true) => ("gateway", split_port(g, 443)), _ => ("PC", split_port(&e.server, 3389)) };
        let (net, note) = probe(&h, p);
        foot += &format!("Network check, {} {}:{}: {:?} ({})\n", what, h, p, net, note);
        f.net = Some(net);
        v = diagnose(&f);
    }
    let out = match v {
        Verdict::Problem { lost, text, hint, retry } => {
            foot += &format!("Cause shown: {} {}\n", text, hint);
            let title = if lost { format!("Disconnected from {}", e.title) } else { format!("Can't connect to {}", e.title) };
            Some(Problem { title, text, hint, log: Some(day_log()), retry: if retry { e.key } else { None } })
        }
        _ => None,
    };
    // move the session's messages into the day's log as one block
    file_session(&e.log, &foot);
    app_log(&format!("[session {}] {}: ended after {}, {}{}", session_id(&e.log), e.server, e.secs, e.exit_text, out.as_ref().map(|p| format!(": {}", p.text)).unwrap_or_default()));
    out
}
fn open_url(u: &str) { let _ = Command::new("open").arg(u).spawn(); }
fn curl_text(url: &str) -> Option<String> {
    let o = Command::new("curl").args(["-sSfL", "--max-time", "20", "-H", "User-Agent: rusty-mstsc",
        "-H", "Accept: application/vnd.github+json", url]).output().ok()?;
    if o.status.success() { Some(String::from_utf8_lossy(&o.stdout).into_owned()) } else { None }
}
fn json_strs(body: &str, key: &str) -> Vec<String> {
    let pat = format!("\"{}\"", key);
    let (mut out, mut from) = (vec![], 0);
    while let Some(i) = body[from..].find(&pat) {
        let mut j = from + i + pat.len();
        let b = body.as_bytes();
        while j < b.len() && matches!(b[j], b' ' | b':' | b'\n' | b'\r' | b'\t') { j += 1; }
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
fn bool_key(seg: &str, key: &str, val: bool) -> bool {
    let t = if val { "true" } else { "false" };
    seg.contains(&format!("\"{}\": {}", key, t)) || seg.contains(&format!("\"{}\":{}", key, t))
}
// one version in the update window
#[derive(Clone, PartialEq, Debug)]
struct Release { ver: String, tag: String, date: String, notes: String }
#[derive(Clone)]
struct Update { link: String, releases: Vec<Release> } // newest first, never empty

// the text of a JSON string field, with \n, \" and \uXXXX decoded; empty if it is missing or null
fn json_text(seg: &str, key: &str) -> String {
    let k = format!("\"{}\"", key);
    let Some(v) = seg.find(&k).and_then(|i| seg[i + k.len()..].trim_start().strip_prefix(':')).and_then(|r| r.trim_start().strip_prefix('"')) else { return String::new() };
    let hex = |c: &mut std::str::Chars| c.by_ref().take(4).fold(0, |n, d| n * 16 + d.to_digit(16).unwrap_or(0));
    let (mut out, mut c) = (String::new(), v.chars());
    while let Some(ch) = c.next() {
        match ch {
            '"' => break,
            '\\' => match c.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r' | 'b' | 'f') => {}
                Some('u') => {
                    let mut n = hex(&mut c);
                    if (0xD800..0xDC00).contains(&n) { // first half of a pair, e.g. an emoji
                        let mut d = c.clone();
                        if (d.next(), d.next()) == (Some('\\'), Some('u')) {
                            let low = hex(&mut d);
                            if (0xDC00..0xE000).contains(&low) { n = 0x10000 + ((n - 0xD800) << 10) + (low - 0xDC00); c = d; }
                        }
                    }
                    out.push(char::from_u32(n).unwrap_or('\u{FFFD}'));
                }
                Some(x) => out.push(x),
                None => break,
            },
            _ => out.push(ch),
        }
    }
    out
}
// the macOS releases newer than `than` in a GitHub release list (or a single release object), newest first.
// Left out: drafts, pre-releases, and releases without a macOS download (Windows only).
fn mac_releases(body: &str, than: &str) -> Vec<Release> {
    // each release starts at its "tag_name" and runs up to the next one (its flags, assets and notes sit inside)
    let starts: Vec<usize> = body.match_indices("\"tag_name\"").map(|(i, _)| i).collect();
    let mut v = vec![];
    for (k, &s) in starts.iter().enumerate() {
        let seg = &body[s..starts.get(k + 1).copied().unwrap_or(body.len())];
        if bool_key(seg, "draft", true) || bool_key(seg, "prerelease", true) { continue; }
        let has_mac = json_strs(seg, "name").iter().any(|n| { let n = n.to_lowercase(); n.contains("macos") && (n.ends_with(".dmg") || n.ends_with(".zip")) });
        let tag = json_text(seg, "tag_name");
        if !has_mac || ver_parts(&tag) <= ver_parts(than) { continue; }
        v.push(Release {
            ver: tag.trim_start_matches('v').to_string(), date: json_text(seg, "published_at").chars().take(10).collect(),
            notes: json_text(seg, "body").chars().take(20_000).collect(), tag,
        });
    }
    v.sort_by_key(|r| std::cmp::Reverse(ver_parts(&r.ver)));
    v
}
fn check_update(src: String, slot: Arc<Mutex<Option<Update>>>) {
    // owner/repo: read the recent release list, not just "latest", because the newest release may be Windows-only
    let repo = if src.starts_with("http") { None } else { Some(src.clone()) };
    let url = match &repo {
        Some(r) => format!("https://api.github.com/repos/{}/releases?per_page=100", r),
        None => src,
    };
    let Some(body) = curl_text(&url) else { return };
    let releases = mac_releases(&body, VERSION);
    let Some(new) = releases.first() else { return };
    let link = match &repo {
        Some(r) => format!("https://github.com/{}/releases/tag/{}", r, new.tag),
        None => format!("{}/releases", GITHUB_URL),
    };
    *slot.lock().unwrap() = Some(Update { link, releases });
}

const XATTR_CMD: &str = "xattr -dr com.apple.quarantine /Applications/rusty-mstsc.app";

fn ok(c: &mut Command) -> Result<(), String> {
    let name = c.get_program().to_string_lossy().into_owned();
    match c.status() { Ok(s) if s.success() => Ok(()), _ => Err(format!("{} failed", name)) }
}
// returns the .app path to relaunch
fn install_update(page: &str, ver: &str) -> Result<PathBuf, String> {
    let (base, tag) = page.split_once("/releases/tag/").ok_or("no direct download")?;
    if !base.starts_with("https://github.com/") { return Err("updates are only downloaded from github.com".into()); }
    if !ver.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)) || tag.contains('/') {
        return Err("unexpected version name in the release".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let app = exe.ancestors().nth(3).filter(|p| p.extension().is_some_and(|x| x == "app"))
        .ok_or("not running from .app")?.to_path_buf();
    if app.to_string_lossy().contains("/AppTranslocation/") { return Err("move app to /Applications first".into()); }
    let tmp = std::env::temp_dir().join(format!("rusty-mstsc-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let zip = format!("rusty-mstsc-{}-macos-arm64.zip", ver);
    for f in [zip.clone(), format!("{}.sha256", zip)] {
        ok(Command::new("curl").args(["-sSfL", "--max-time", "600", "-o"]).arg(tmp.join(&f))
            .arg(format!("{}/releases/download/{}/{}", base, tag, f)))?;
    }
    ok(Command::new("shasum").args(["-a", "256", "-c"]).arg(format!("{}.sha256", zip)).current_dir(&tmp))?;
    ok(Command::new("ditto").args(["-x", "-k"]).arg(tmp.join(&zip)).arg(&tmp))?;
    let new = tmp.join("rusty-mstsc.app");
    ok(Command::new("codesign").args(["--verify", "--deep", "--strict"]).arg(&new))?;
    let old = app.with_extension("app.old");
    let _ = std::fs::remove_dir_all(&old);
    std::fs::rename(&app, &old).map_err(|e| format!("cannot replace app: {}", e))?;
    if let Err(e) = ok(Command::new("ditto").arg(&new).arg(&app)) {
        let _ = std::fs::remove_dir_all(&app);
        let _ = std::fs::rename(&old, &app); // roll back
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(&old);
    let _ = std::fs::remove_dir_all(&tmp);
    Ok(app)
}

// 1:05 or 1:02:05 for the time a session has been open
fn fmt_duration(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

// the FreeRDP command-line arguments for one device, with optional gateway
fn build_args(h: &Host, server: &str, user: &str, pass: &str, gw: Option<&Gateway>) -> Vec<String> {
    let mut a: Vec<String> = vec![format!("/v:{}", server)];
    if !user.is_empty() { a.push(format!("/u:{}", user)); }
    if !pass.is_empty() { a.push(format!("/p:{}", pass)); }
    if h.res >= 8 {
        // native full screen. FreeRDP connects at the screen's point size, then asks the server to switch to
        // the window's real pixel size and scale (200% on Retina). build-app.sh patches FreeRDP so that
        // request is actually sent in full screen. /size is ignored by FreeRDP when /f is set.
        a.push("/f".into());
        a.push("+dynamic-resolution".into());
    } else {
        let (w, hh) = RES[h.res as usize];
        a.push(format!("/size:{}x{}", w, hh));
        // resize the remote desktop with the window (hosts without support: the window just cannot be resized).
        // FreeRDP does not allow both options together.
        a.push(if h.dynres && !h.multimon { "+dynamic-resolution".into() } else { "/smart-sizing".into() });
    }
    if h.multimon { a.push("/multimon".into()); }
    a.push(format!("/bpp:{}", BPP[h.color.min(3)]));
    a.push(if h.clipboard { "/clipboard:direction-to:all".into() } else { "-clipboard".into() });
    if h.printers { a.push("/printer".into()); }
    if h.drives { a.push("+drives".into()); }
    if h.smart { a.push("/smartcard".into()); }
    a.push(format!("/audio-mode:{}", h.audio.min(2)));
    a.push(if h.keyb == 0 { "-grab-keyboard".into() } else { "+grab-keyboard".into() });
    if h.admin { a.push("/admin".into()); }
    a.push(format!("/network:{}", NETNAME[h.perf.min(6)]));
    for i in 0..6 { a.push(format!("{}{}", if h.feats[i] { "+" } else { "-" }, FEAT_FLAG[i])); }
    a.push(format!("/cache:bitmap:{}", if h.bmp { "on" } else { "off" }));
    a.push(if h.recon { "+auto-reconnect".into() } else { "-auto-reconnect".into() });
    match h.auth { 0 => a.push("/cert:ignore".into()), 1 => a.push("/cert:deny".into()), _ => {} }
    if let Some(g) = gw {
        let mut s = format!("/gateway:g:{},usage-method:{}", g.host.trim(), if g.bypass { "detect" } else { "direct" });
        match g.logon {
            // 1 and 3 carry a user name/password; for 3 the caller has already filled them from the saved credential
            1 | 3 => {
                if !g.user.is_empty() { s += &format!(",u:{}", g.user); }
                if !g.pass.is_empty() { s += &format!(",p:{}", g.pass); }
            }
            2 => s += &format!(",access-token:{}", g.token.trim()), // RD Gateway access token (PAA)
            _ => {}
        }
        a.push(s);
    }
    a
}

// .rdp file text for one device. The password and the gateway token are never written.
fn rdp_text(h: &Host, user: &str, gw: Option<&Gateway>) -> String {
    let (w, hh) = if h.res >= 8 { (1920, 1080) } else { RES[h.res as usize] };
    let mut o = String::new();
    o += &format!("full address:s:{}\nusername:s:{}\n", h.name.trim(), user);
    o += &format!("screen mode id:i:{}\ndesktopwidth:i:{}\ndesktopheight:i:{}\n", if h.res >= 8 { 2 } else { 1 }, w, hh);
    o += &format!("session bpp:i:{}\nuse multimon:i:{}\ndisplayconnectionbar:i:{}\n", BPP[h.color.min(3)], h.multimon as i32, h.bar as i32);
    o += &format!("dynamic resolution:i:{}\n", h.dynres as i32);
    o += &format!("audiomode:i:{}\nkeyboardhook:i:{}\n", h.audio, h.keyb);
    o += &format!("redirectprinters:i:{}\nredirectclipboard:i:{}\nredirectsmartcards:i:{}\ndrivestoredirect:s:{}\n",
        h.printers as i32, h.clipboard as i32, h.smart as i32, if h.drives { "*" } else { "" });
    o += &format!("bitmapcachepersistenable:i:{}\nautoreconnection enabled:i:{}\n", h.bmp as i32, h.recon as i32);
    o += &format!("administrative session:i:{}\n", h.admin as i32);
    o += &format!("authentication level:i:{}\nenablecredsspsupport:i:1\nprompt for credentials:i:1\n", h.auth);
    let (gh, usage, prof, src) = match gw {
        Some(g) => (g.host.trim().to_string(), if g.bypass { 2 } else { 1 }, 1, CREDSRC[g.logon.min(3)]),
        None => (String::new(), 4, 0, CREDSRC[0]),
    };
    o += &format!("gatewayhostname:s:{}\ngatewayusagemethod:i:{}\ngatewayprofileusagemethod:i:{}\ngatewaycredentialssource:i:{}\n", gh, usage, prof, src);
    o
}

fn check_gw(g: &Gateway) -> Result<(), String> {
    if g.name.trim().is_empty() { return Err("Enter a gateway name".into()); }
    if g.host.trim().is_empty() { return Err("Enter the gateway server name".into()); }
    if g.logon == 1 && (g.user.contains(',') || g.pass.contains(',')) { return Err("Gateway user/password must not contain ','".into()); }
    if g.logon == 2 && g.token.trim().is_empty() { return Err("Enter the Gateway Access Token".into()); }
    if g.logon == 3 && g.cred.is_none() { return Err("Choose a saved credential for this gateway".into()); }
    Ok(())
}

// the gateway with its login filled in: for "Saved credential" the user/password come from the linked credential
fn resolved_gw(creds: &[Cred], g: &Gateway) -> Gateway {
    let mut r = g.clone();
    if g.logon == 3 {
        let c = g.cred.and_then(|id| creds.iter().find(|c| c.id == id));
        r.user = c.map(|c| c.user.clone()).unwrap_or_default();
        r.pass = c.map(|c| c.pass.clone()).unwrap_or_default();
    }
    r
}

impl App {
    fn new() -> Self {
        let mut a = App {
            section: Section::Devices, search: String::new(), selected: None,
            hosts: vec![], creds: vec![], gws: vec![],
            edit_host: None, edit_cred: None, edit_gw: None, confirm_del: None, cred_prompt: None,
            status: String::new(), freerdp: String::new(), update_src: DEFAULT_UPDATE_SRC.into(), loglevel: String::new(),
            upd: Arc::new(Mutex::new(None)), upd_prompt: None,
            upd_result: Arc::new(Mutex::new(None)), upd_busy: false, upd_manual: false,
            sessions: vec![], last_log: newest_log(), vault_saved: String::new(), vault_locked: false,
            sort_by: SortBy::Name, sort_desc: false, shown_order: vec![],
            multi: Default::default(), confirm_batch: None, band_origin: None, band_active: false, band_empty: false, problems: vec![], explained: Default::default(), checking: 0, show_sessions: false, quick: Quick { server: String::new(), user: String::new(), pass: String::new(), gw: QuickGw::None,
                manual: Gateway::default(), session: Host::default(), tab: Tab::Display },
            tab: Tab::Display, theme: None, dark: true, defaults_dirty: false, toast: None, defaults: Host::default(), logo: None,
        };
        purge_logs(&log_dir());
        file_leftovers();
        app_log(&format!("rusty-mstsc {} started, macOS {}", VERSION, os_version()));
        let mut lg = Legacy::default();
        a.cfg_load(&mut lg);
        a.dark = a.theme.unwrap_or(a.dark);
        a.vault_load(&mut lg);
        a.migrate(lg);
        if !a.update_src.is_empty() && a.update_src != "off" {
            let (src, slot) = (a.update_src.clone(), a.upd.clone());
            std::thread::spawn(move || check_update(src, slot));
        }
        a
    }

    // ---------- config (no secrets on disk) ----------
    fn cfg_load(&mut self, lg: &mut Legacy) {
        let Ok(s) = std::fs::read_to_string(cfg_path()) else { return };
        for l in s.lines() {
            let Some((k, v)) = l.split_once('=') else { continue };
            let f: Vec<&str> = v.split('|').collect();
            let g = |i: usize| f.get(i).unwrap_or(&"").to_string();
            match k {
                "host" => { if let Some(h) = Host::from_line(v) { self.hosts.push(h); } }
                "hist" => lg.hist.push((g(0), g(1), g(2))),
                "gw" => {
                    if g(0) == "1" && !g(1).is_empty() {
                        lg.gw = Some((g(1), g(2).parse::<usize>().unwrap_or(0).min(2), g(3) == "1", g(4)));
                    }
                }
                "sort" => self.sort_by = SortBy::from_code(v),
                "sortdesc" => self.sort_desc = v == "1",
                "freerdp" => self.freerdp = v.into(),
                "loglevel" => self.loglevel = v.into(),
                "update" => self.update_src = v.into(),
                "theme" => self.theme = match v { "dark" => Some(true), "light" => Some(false), _ => None },
                "quick" => self.quick.session = Host::parse_fields(v),
                "defaults" => self.defaults = Host::parse_fields(v),
                _ => {}
            }
        }
    }
    fn cfg_save(&mut self) -> bool {
        let mut o = String::new();
        for h in &self.hosts { o += &format!("host={}\n", h.to_line()); }
        o += &format!("sort={}\nsortdesc={}\n", self.sort_by.code(), bit(self.sort_desc));
        if !self.freerdp.is_empty() { o += &format!("freerdp={}\n", self.freerdp); }
        if !self.loglevel.is_empty() { o += &format!("loglevel={}\n", self.loglevel); }
        o += &format!("theme={}\n", match self.theme { Some(true) => "dark", Some(false) => "light", None => "system" });
        o += &format!("quick={}\n", self.quick.session.to_line());
        o += &format!("defaults={}\n", self.defaults.to_line());
        o += &format!("update={}\n", self.update_src);
        let p = cfg_path();
        let wrote = std::fs::write(&p, o).is_ok();
        if wrote { private_file(&p); }
        self.vault_save() && wrote
    }
    fn save_quiet(&mut self) { self.save_say(""); }
    // save, then show a short note, or a dialog if saving failed
    fn save_say(&mut self, done: &str) {
        if !self.cfg_save() { self.tell("Not saved", "The changes could not be saved to disk or to the Keychain.", "If macOS asks, allow rusty-mstsc to use the Keychain."); }
        else if !done.is_empty() { self.status = done.into(); }
    }
    // show a message as a dialog (and log it)
    fn tell(&mut self, title: &str, text: impl Into<String>, hint: &str) {
        let p = Problem { title: title.into(), text: text.into(), hint: hint.into(), log: None, retry: None };
        app_log(&format!("{}: {}", p.title, p.text));
        if !self.problems.contains(&p) { self.problems.push(p); }
    }

    // ---------- secrets: one Keychain item (credentials + gateways) ----------
    fn vault_text(&self) -> String {
        let mut o = String::new();
        for c in &self.creds {
            o += &format!("cred{SEP}{}{SEP}{}{SEP}{}{SEP}{}{SEP}{}\n", c.id, c.name, c.user, c.pass, c.modified);
        }
        for g in &self.gws {
            o += &format!("gw{SEP}{}{SEP}{}{SEP}{}{SEP}{}{SEP}{}{SEP}{}{SEP}{}{SEP}{}{SEP}{}{SEP}{}\n",
                g.id, g.name, g.host, g.logon, bit(g.bypass), g.user, g.pass, g.token, g.modified, opt_id(g.cred));
        }
        o
    }
    // returns how many lines were not recognised (they must not be overwritten by a later save)
    fn vault_parse(&mut self, t: &str, lg: &mut Legacy) -> usize {
        let mut unknown = 0;
        for l in t.lines() {
            if l.trim().is_empty() { continue; }
            let f: Vec<&str> = l.split(SEP).collect();
            match f.as_slice() {
                // credential line written before the modified field existed
                ["cred", id, name, user, pass] => self.creds.push(Cred {
                    id: id.parse::<u64>().unwrap_or(0), name: name.to_string(), user: user.to_string(), pass: pass.to_string(),
                    modified: 0,
                }),
                ["cred", id, name, user, pass, modified] => self.creds.push(Cred {
                    id: id.parse::<u64>().unwrap_or(0), name: name.to_string(), user: user.to_string(), pass: pass.to_string(),
                    modified: modified.parse::<i64>().unwrap_or(0),
                }),
                ["gw", id, name, host, logon, bypass, user, pass, token, modified, cred] => self.gws.push(Gateway {
                    id: id.parse::<u64>().unwrap_or(0), name: name.to_string(), host: host.to_string(),
                    logon: logon.parse::<usize>().unwrap_or(0).min(3), bypass: *bypass == "1",
                    user: user.to_string(), pass: pass.to_string(), token: token.to_string(),
                    modified: modified.parse::<i64>().unwrap_or(0), cred: cred.parse::<u64>().ok(),
                }),
                // gateway line written before the modified/cred fields existed
                ["gw", id, name, host, logon, bypass, user, pass, token] => self.gws.push(Gateway {
                    id: id.parse::<u64>().unwrap_or(0), name: name.to_string(), host: host.to_string(),
                    logon: logon.parse::<usize>().unwrap_or(0).min(2), bypass: *bypass == "1",
                    user: user.to_string(), pass: pass.to_string(), token: token.to_string(),
                    ..Default::default()
                }),
                // old single-gateway vault line
                ["gw", tok, pass] => lg.gw_secret = Some((tok.to_string(), pass.to_string())),
                // old per-host logon line
                ["rdp", h, u, p] => lg.rdp.push((h.to_string(), u.to_string(), p.to_string())),
                _ => unknown += 1,
            }
        }
        unknown
    }
    fn vault_load(&mut self, lg: &mut Legacy) {
        match kc_read(KC_SVC, KC_ACCT) {
            Err(()) => {
                self.vault_locked = true;
                self.tell("Credentials not loaded", "Access to the Keychain was denied.", "Restart rusty-mstsc and choose Allow when macOS asks.");
            }
            Ok(Some(t)) => {
                let unknown = self.vault_parse(&t, lg);
                if unknown > 0 {
                    // never overwrite data this version does not understand
                    self.vault_locked = true;
                    self.tell("Some credentials not loaded", format!("{} saved entries could not be read.", unknown), "The Keychain was left unchanged.");
                }
                self.vault_saved = self.vault_text();
            }
            Ok(None) => {
                // first run with the single item: collect the old per-host items (moved in migrate(), then removed)
                let (mut tok, mut pass) = (String::new(), String::new());
                if let Ok(Some(v)) = kc_read(KC_GW_OLD, "token") { tok = v; lg.old_items.push((KC_GW_OLD, "token".into())); }
                if let Ok(Some(v)) = kc_read(KC_GW_OLD, "password") { pass = v; lg.old_items.push((KC_GW_OLD, "password".into())); }
                if !tok.is_empty() || !pass.is_empty() { lg.gw_secret = Some((tok, pass)); }
                for (server, _, _) in lg.hist.clone() {
                    let h = host_of(&server);
                    if let Ok(Some(v)) = kc_read(KC_RDP_OLD, &h) {
                        if let Some((u, p)) = v.split_once('\n') {
                            lg.rdp.push((h.clone(), u.into(), p.into()));
                            lg.old_items.push((KC_RDP_OLD, h));
                        }
                    }
                }
            }
        }
    }
    fn vault_save(&mut self) -> bool {
        if self.vault_locked { return false; }
        let t = self.vault_text();
        if t == self.vault_saved { return true; }
        let ok = if t.is_empty() { kc_del(KC_SVC, KC_ACCT); true } else { kc_set(KC_SVC, KC_ACCT, &t) };
        if ok { self.vault_saved = t; }
        ok
    }

    // converts the old layout (hist/gw lines, per-host logon lines) into devices, credentials and gateways
    fn migrate(&mut self, lg: Legacy) {
        if lg.hist.is_empty() && lg.gw.is_none() && lg.rdp.is_empty() && lg.old_items.is_empty() { return; }
        if let Some((host, logon, bypass, user)) = lg.gw.clone() {
            let (token, pass) = lg.gw_secret.clone().unwrap_or_default();
            self.add_gw(Gateway { name: host.clone(), host, logon, bypass, user, pass, token, ..Default::default() });
        }
        let mut cred_of: Vec<(String, u64)> = vec![];
        for (h, u, p) in lg.rdp.clone() {
            let id = self.add_cred(&format!("{u}@{h}"), &u, &p);
            cred_of.push((h.to_lowercase(), id));
        }
        for (server, user, gwhost) in lg.hist {
            let key = host_of(&server).to_lowercase();
            let cred = match cred_of.iter().find(|(h, _)| *h == key) {
                Some((_, id)) => Some(*id),
                None if !user.is_empty() => Some(self.add_cred(&user, &user, "")),
                None => None,
            };
            let gw = if gwhost.is_empty() { None } else { self.gws.iter().find(|g| g.host.eq_ignore_ascii_case(&gwhost)).map(|g| g.id) };
            self.hosts.push(Host { name: server, cred, gw, ..Host::default() });
        }
        if self.cfg_save() {
            self.status = "Saved connections were converted to the new format".into();
            // the content is now in the vault: remove the pre-vault Keychain items
            if !self.vault_locked && self.vault_saved == self.vault_text() {
                for (svc, acct) in lg.old_items { kc_del(svc, &acct); }
            }
        }
    }

    fn new_id(&self) -> u64 {
        self.creds.iter().map(|c| c.id).chain(self.gws.iter().map(|g| g.id)).max().unwrap_or(0) + 1
    }
    fn add_cred(&mut self, name: &str, user: &str, pass: &str) -> u64 {
        let id = self.new_id();
        self.creds.push(Cred { id, name: clean(name), user: clean(user), pass: clean(pass), modified: now_ts() });
        id
    }
    fn add_gw(&mut self, mut g: Gateway) -> u64 {
        g.id = self.new_id();
        g.modified = now_ts();
        let id = g.id;
        self.gws.push(g);
        id
    }
    fn cred_by(&self, id: Option<u64>) -> Option<&Cred> {
        let id = id?;
        self.creds.iter().find(|c| c.id == id)
    }
    fn gw_by(&self, id: Option<u64>) -> Option<&Gateway> {
        let id = id?;
        self.gws.iter().find(|g| g.id == id)
    }

    // ---------- device actions ----------
    // save the device editor: first the new credential/gateway typed in it, then the device. Returns the device's index.
    fn commit_edit(&mut self, e: &mut HostEdit) -> Result<usize, String> {
        if e.h.name.trim().is_empty() { return Err("Enter the computer or server name.".into()); }
        if e.new_cred && e.user.trim().is_empty() { return Err("Enter a user name for the new credential.".into()); }
        if e.new_gw {
            e.gw.name = e.gw.host.trim().into();
            if e.gw.name.is_empty() { return Err("Enter the gateway server name.".into()); }
            check_gw(&e.gw)?;
        }
        if e.new_cred { e.h.cred = Some(self.add_cred(&format!("{}@{}", e.user.trim(), host_of(&e.h.name)), &e.user, &e.pass)); }
        if e.new_gw {
            let mut g = e.gw.clone();
            for f in [&mut g.name, &mut g.host, &mut g.user, &mut g.token] { *f = clean(f.trim()); }
            g.pass = clean(&g.pass);
            e.h.gw = Some(self.add_gw(g));
        }
        self.commit_host(e.idx, e.h.clone());
        Ok(e.idx.filter(|i| *i < self.hosts.len()).unwrap_or(self.hosts.len() - 1))
    }
    fn commit_host(&mut self, idx: Option<usize>, mut h: Host) {
        h.name = clean(h.name.trim());
        h.friendly = clean(h.friendly.trim());
        match idx {
            Some(i) if i < self.hosts.len() => self.hosts[i] = h,
            _ => {
                self.hosts.push(h);
                let n = self.hosts.len() - 1;
                self.select_only(n);
            }
        }
        self.save_say("Saved");
    }
    fn duplicate(&mut self, i: usize) {
        if let Some(mut h) = self.hosts.get(i).cloned() {
            let base = if h.friendly.is_empty() { h.name.clone() } else { h.friendly.clone() };
            h.friendly = format!("{} (copy)", base);
            self.hosts.insert(i + 1, h);
            self.select_only(i + 1);
            self.save_quiet();
        }
    }
    fn export_host(&mut self, i: usize) {
        let Some(h) = self.hosts.get(i).cloned() else { return };
        let user = self.cred_by(h.cred).map(|c| c.user.clone()).unwrap_or_default();
        let gw = self.gw_by(h.gw).cloned();
        let shown = if h.friendly.is_empty() { h.name.clone() } else { h.friendly.clone() };
        let base: String = shown.chars().map(|c| if c.is_alphanumeric() || "-_.".contains(c) { c } else { '_' }).collect();
        let Some(path) = rfd::FileDialog::new().add_filter("RDP files", &["rdp"]).set_file_name(format!("{base}.rdp")).save_file() else { return };
        match std::fs::write(&path, rdp_text(&h, &user, gw.as_ref())) {
            Ok(()) => self.status = format!("Exported {} (password and gateway token not included)", base),
            Err(e) => self.tell("Export failed", e.to_string(), "Choose another folder."),
        }
    }
    // reads a .rdp file into a new device (and a credential for its user name)
    // kept for a future Import entry point; the header button was removed
    #[allow(dead_code)]
    fn import_rdp(&mut self) {
        let Some(p) = rfd::FileDialog::new().add_filter("RDP files", &["rdp"]).pick_file() else { return };
        let Ok(b) = std::fs::read(&p) else { self.tell("Import failed", "The file cannot be read.", ""); return };
        let t = if b.starts_with(&[0xFF, 0xFE]) {
            let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            String::from_utf16_lossy(&u)
        } else { String::from_utf8_lossy(&b).into_owned() };
        let mut h = self.fresh_host();
        let (mut dw, mut dh, mut full) = (0u32, 0u32, false);
        let (mut server, mut user, mut gh) = (String::new(), String::new(), String::new());
        let (mut gum, mut gcs, mut tok) = (-1i32, -1i32, String::new());
        for l in t.lines() {
            let mut it = l.trim().splitn(3, ':');
            let (Some(k), Some(_), Some(v)) = (it.next(), it.next(), it.next()) else { continue };
            let n = v.trim().parse::<i32>().unwrap_or(0);
            match k.trim().to_lowercase().as_str() {
                "full address" => server = v.trim().into(),
                "username" => user = v.trim().into(),
                "gatewayhostname" => gh = v.trim().into(),
                "gatewayusagemethod" => gum = n,
                "gatewaycredentialssource" => gcs = n,
                "gatewayaccesstoken" => tok = v.trim().into(),
                "redirectclipboard" => h.clipboard = n == 1,
                "redirectprinters" => h.printers = n == 1,
                "redirectsmartcards" => h.smart = n == 1,
                "drivestoredirect" => h.drives = !v.is_empty(),
                "screen mode id" => full = n == 2,
                "desktopwidth" => dw = n as u32,
                "desktopheight" => dh = n as u32,
                "session bpp" => if let Some(i) = BPP.iter().position(|b| *b as i32 == n) { h.color = i },
                "use multimon" => h.multimon = n == 1,
                "dynamic resolution" => h.dynres = n == 1,
                "audiomode" => h.audio = n.clamp(0, 2) as usize,
                "keyboardhook" => h.keyb = n.clamp(0, 2) as usize,
                "authentication level" => h.auth = n.clamp(0, 2) as usize,
                "bitmapcachepersistenable" => h.bmp = n == 1,
                "autoreconnection enabled" => h.recon = n == 1,
                "displayconnectionbar" => h.bar = n == 1,
                "administrative session" => h.admin = n == 1,
                _ => {}
            }
        }
        if server.is_empty() { self.tell("Import failed", "The file does not name a PC.", ""); return; }
        h.name = clean(&server);
        h.res = if full { 8 } else { RES.iter().position(|r| r.0 == dw && r.1 == dh).unwrap_or(2) as u32 };
        if !user.is_empty() { h.cred = Some(self.add_cred(&format!("{}@{}", user, host_of(&server)), &user, "")); }
        let use_gw = !gh.is_empty() && gum != 0 && gum != 4;
        if use_gw {
            let existing = self.gws.iter().find(|g| g.host.eq_ignore_ascii_case(&gh)).map(|g| g.id);
            h.gw = Some(match existing {
                Some(id) => id,
                None => self.add_gw(Gateway {
                    name: clean(&gh), host: clean(&gh), bypass: gum == 2,
                    logon: if !tok.is_empty() || gcs == 5 { 2 } else if gcs == 0 { 1 } else { 0 },
                    token: clean(&tok), ..Default::default()
                }),
            });
        }
        self.hosts.push(h);
        let n = self.hosts.len() - 1;
        self.select_only(n);
        self.save_quiet();
        self.status = "Imported".into();
    }

    // ---------- credential and gateway actions ----------
    fn open_cred_edit(&mut self, id: Option<u64>) {
        let c = self.cred_by(id).cloned().unwrap_or_default();
        self.edit_cred = Some(CredEdit { id, c });
    }
    fn commit_cred(&mut self, id: Option<u64>, mut c: Cred) {
        c.name = clean(c.name.trim());
        c.user = clean(c.user.trim());
        c.pass = clean(&c.pass);
        c.modified = now_ts();
        match id.and_then(|i| self.creds.iter().position(|x| x.id == i)) {
            Some(p) => { c.id = self.creds[p].id; self.creds[p] = c; }
            None => {
                c.id = self.new_id();
                self.creds.push(c);
            }
        }
        self.save_say("Credential saved");
    }
    fn open_gw_edit(&mut self, id: Option<u64>) {
        let g = self.gw_by(id).cloned().unwrap_or_default();
        self.edit_gw = Some(GwEdit { id, g });
    }
    fn commit_gw(&mut self, id: Option<u64>, mut g: Gateway) {
        g.name = clean(g.name.trim());
        g.host = clean(g.host.trim());
        g.user = clean(g.user.trim());
        g.pass = clean(&g.pass);
        g.token = clean(g.token.trim());
        g.modified = now_ts();
        match id.and_then(|i| self.gws.iter().position(|x| x.id == i)) {
            Some(p) => { g.id = self.gws[p].id; self.gws[p] = g; }
            None => {
                g.id = self.new_id();
                self.gws.push(g);
            }
        }
        self.save_say("Gateway saved");
    }
    fn do_delete(&mut self, d: Del) {
        match d {
            Del::Host(i) => { if i < self.hosts.len() { self.hosts.remove(i); } self.multi.clear(); self.selected = None; }
            Del::Cred(id) => {
                self.creds.retain(|c| c.id != id);
                for h in &mut self.hosts { if h.cred == Some(id) { h.cred = None; } }
                for g in &mut self.gws { if g.cred == Some(id) { g.cred = None; } }
            }
            Del::Gw(id) => {
                self.gws.retain(|g| g.id != id);
                for h in &mut self.hosts { if h.gw == Some(id) { h.gw = None; } }
            }
        }
        self.save_quiet();
    }

    // ---------- connecting ----------
    fn find_freerdp(&self) -> Option<PathBuf> {
        if !self.freerdp.is_empty() { return Some(PathBuf::from(&self.freerdp)); }
        let names = ["sdl-freerdp3", "sdl3-freerdp3", "sdl-freerdp", "sdl3-freerdp", "xfreerdp3", "xfreerdp"];
        let mut dirs: Vec<PathBuf> = vec![];
        // 1) bundled copy: rusty-mstsc.app/Contents/Helpers/rusty-session.app/Contents/MacOS
        if let Ok(exe) = std::env::current_exe() {
            if let Some(contents) = exe.parent().and_then(|p| p.parent()) { dirs.push(contents.join("Helpers/rusty-session.app/Contents/MacOS")); }
        }
        // 2) dev build: vendor/freerdp/bin (made by build-app.sh)
        dirs.push(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/vendor/freerdp/bin")));
        // 3) system install fallback
        dirs.extend(std::env::var("PATH").unwrap_or_default().split(':').map(PathBuf::from));
        dirs.push("/opt/homebrew/bin".into());
        dirs.push("/usr/local/bin".into());
        for d in dirs { for n in names { let p = d.join(n); if p.is_file() { return Some(p); } } }
        None
    }

    // Connect button / double-click: uses the device's saved credential and gateway; asks only for what is missing
    fn connect(&mut self, idx: usize) {
        let Some(h) = self.hosts.get(idx).cloned() else { return };
        if h.name.trim().is_empty() { self.tell("Can't connect", "This device has no PC name.", "Add it under Configure."); return; }
        let cred = self.cred_by(h.cred).cloned();
        let gw = self.gw_by(h.gw).cloned().map(|g| resolved_gw(&self.creds, &g));
        if let Err((t, hint)) = self.gw_problem(gw.as_ref()) { self.tell("Can't connect", t, hint); return; }
        let (user, pass) = cred.map(|c| (c.user, c.pass)).unwrap_or_default();
        self.connect_with(h, Some(idx), user, pass, gw);
    }
    // start, or first ask for whatever is missing
    fn connect_with(&mut self, h: Host, idx: Option<usize>, user: String, pass: String, gw: Option<Gateway>) {
        let need_gw = gw.as_ref().map_or(false, |g| (g.logon == 1 || g.logon == 3) && (g.user.is_empty() || g.pass.is_empty()));
        if user.is_empty() || pass.is_empty() || need_gw {
            let (gw_user, gw_pass) = gw.as_ref().map(|g| (g.user.clone(), g.pass.clone())).unwrap_or_default();
            self.cred_prompt = Some(CredPrompt { host: h, idx, gw, user, pass, need_gw, gw_user, gw_pass, save: false });
            return;
        }
        self.launch(h, idx, user, pass, gw);
    }
    fn connect_quick(&mut self) {
        let mut h = self.quick.session.clone();
        h.name = self.quick.server.trim().into();
        if h.name.is_empty() { self.tell("Can't connect", "Enter the computer or server name.", ""); return; }
        let gw = match self.quick.gw {
            QuickGw::None => None,
            QuickGw::Saved(id) => self.gw_by(Some(id)).cloned(),
            QuickGw::Manual => {
                let mut g = self.quick.manual.clone();
                g.name = g.host.trim().into();
                if let Err(m) = check_gw(&g) { self.tell("Can't connect", if g.host.trim().is_empty() { "Enter the gateway server name.".into() } else { m }, ""); return; }
                Some(g)
            }
        };
        if let Err((t, hint)) = self.gw_problem(gw.as_ref()) { self.tell("Can't connect", t, hint); return; }
        let gw = gw.map(|g| resolved_gw(&self.creds, &g));
        self.connect_with(h, None, self.quick.user.trim().to_string(), self.quick.pass.clone(), gw);
    }
    fn gw_problem(&self, g: Option<&Gateway>) -> Result<(), (String, &'static str)> {
        let Some(g) = g else { return Ok(()) };
        let what = if g.host.trim().is_empty() { "server name" } else if g.logon == 2 && g.token.trim().is_empty() { "access token" }
            else if g.logon == 3 && g.cred.is_none() { "saved credential" } else { return Ok(()) };
        Err((format!("Gateway \"{}\" has no {}.", g.name, what), "Add it under Gateways."))
    }

    fn fresh_host(&self) -> Host {
        Host { name: String::new(), friendly: String::new(), cred: None, gw: None, fav: false, last_connected: 0, ..self.defaults.clone() }
    }

    // several devices at once: start those whose credentials are saved, list the ones that need a password
    fn connect_many(&mut self, idx: Vec<usize>) {
        let mut skipped: Vec<String> = vec![];
        for i in idx {
            let name = self.hosts.get(i).map(|h| h.name.trim().to_string()).unwrap_or_default();
            self.connect(i);
            if self.cred_prompt.take().is_some() { skipped.push(name); }
        }
        if !skipped.is_empty() { self.tell("Password needed", format!("Not connected: {}", skipped.join(", ")), "Connect these one at a time to enter the password."); }
    }

    // ask FreeRDP to quit (SIGTERM, so it can log off cleanly); hard-kill only if that fails
    fn disconnect(&mut self, k: usize) {
        let Some(s) = self.sessions.get_mut(k) else { return };
        if s.killed { return; }
        s.killed = true;
        let pid = s.child.id().to_string();
        let sent = Command::new("kill").args(["-TERM", &pid]).status().map_or(false, |st| st.success());
        if !sent { let _ = s.child.kill(); }
    }

    fn submit_prompt(&mut self, p: CredPrompt) {
        let (mut h, mut gw) = (p.host, p.gw);
        if let Some(g) = gw.as_mut() {
            if p.need_gw { g.user = p.gw_user.clone(); g.pass = p.gw_pass.clone(); }
        }
        if let (true, Some(idx)) = (p.save, p.idx.filter(|i| *i < self.hosts.len())) {
            // update the device's credential if it is the same user, otherwise make a new one for this device
            let same = self.cred_by(h.cred).filter(|c| c.user.eq_ignore_ascii_case(p.user.trim())).map(|c| c.id);
            match same {
                Some(id) => {
                    if let Some(c) = self.creds.iter_mut().find(|c| c.id == id) { c.pass = clean(&p.pass); c.modified = now_ts(); }
                }
                None => {
                    let name = format!("{}@{}", p.user.trim(), host_of(&h.name));
                    let id = self.add_cred(&name, &p.user, &p.pass);
                    self.hosts[idx].cred = Some(id);
                    h.cred = Some(id);
                }
            }
            self.save_quiet();
        }
        self.launch(h, p.idx, p.user, p.pass, gw);
    }

    fn launch(&mut self, h: Host, idx: Option<usize>, user: String, pass: String, gw: Option<Gateway>) {
        let server = h.name.trim().to_string();
        if self.sessions.iter().any(|s| s.server.eq_ignore_ascii_case(&server) && s.user.eq_ignore_ascii_case(&user)) {
            self.tell("Already connected", format!("A session to {} is already open.", server), "");
            return;
        }
        if server.contains(|c: char| c == ',' || c.is_whitespace()) || gw.as_ref().is_some_and(|g| g.host.trim().contains(|c: char| c == ',' || c.is_whitespace())) {
            self.tell("Can't connect", "PC and gateway names must not contain spaces or commas.", "Correct the name under Configure or Gateways.");
            return;
        }
        let Some(bin) = self.find_freerdp() else {
            self.tell("Can't connect", "FreeRDP is missing from the app.", "Reinstall rusty-mstsc, or build it with ./build-app.sh.");
            return;
        };
        let args = build_args(&h, &server, &user, &pass, gw.as_ref());
        if args.iter().any(|a| a.contains('\n')) { self.tell("Can't connect", "A field contains a line break.", "Correct it under Configure, Credentials or Gateways."); return; }
        purge_logs(&log_dir());
        let log = session_file();
        let via = match &gw {
            Some(g) => format!("{} ({}), logon: {}, skip for local addresses: {}", g.name, g.host.trim(), LOGON[g.logon.min(3)], if g.bypass { "yes" } else { "no" }),
            None => "none".into(),
        };
        log_append(&log, &format!("rusty-mstsc {}, macOS {} ({})\nStarted: {}\nPC: {}\nUser: {}\nGateway: {}\nFreeRDP: {}\nOptions: {}\n\n",
            VERSION, os_version(), std::env::consts::ARCH, chrono::Local::now().format("%Y-%m-%d %H:%M:%S %:z"), server, user, via, bin.display(), redact(&args)));
        app_log(&format!("[session {}] {}: connecting (gateway: {})", session_id(&log), server, gw.as_ref().map_or("none", |g| g.host.trim())));
        let (so, se) = match std::fs::OpenOptions::new().append(true).open(&log).and_then(|f| f.try_clone().map(|g| (f, g))) {
            Ok((a, b)) => (Stdio::from(a), Stdio::from(b)),
            Err(_) => (Stdio::null(), Stdio::null()),
        };
        let mut cmd = Command::new(&bin);
        if std::env::var_os("SSL_CERT_FILE").is_none() {
            cmd.env("SSL_CERT_FILE", "/etc/ssl/cert.pem");
        }
        cmd.env("SDL_MAC_BACKGROUND_APP", "1");
        // FreeRDP writes to the log file itself, so that its lines are in time order
        if let (Some(d), Some(n)) = (log.parent(), log.file_name()) {
            cmd.env("WLOG_APPENDER", "FILE").env("WLOG_FILEAPPENDER_OUTPUT_FILE_PATH", d).env("WLOG_FILEAPPENDER_OUTPUT_FILE_NAME", n);
        }
        let mut child = match cmd.arg("/args-from:stdin").stdin(Stdio::piped()).stdout(so).stderr(se).spawn() {
            Ok(c) => c,
            Err(e) => { self.tell("Can't connect", format!("FreeRDP could not be started: {}", e), "Reinstall rusty-mstsc."); return; }
        };
        if let Some(mut si) = child.stdin.take() { let _ = si.write_all((args.join("\n") + "\n").as_bytes()); }
        for s in &mut self.sessions { s.front_until = None; } // only newest takes focus
        self.last_log = day_log();
        self.sessions.push(Session { child, server: server.clone(), user, log, front_until: Some(Instant::now() + Duration::from_secs(10)), started: Instant::now(), killed: false,
            title: if h.friendly.is_empty() { server.clone() } else { h.friendly.clone() }, key: idx.map(|_| host_key(&h)), shown_at: None, hidden: false, gw: gw.as_ref().map(|g| (g.host.clone(), g.logon)) });
        if let Some(h) = idx.and_then(|i| self.hosts.get_mut(i)) { h.last_connected = now_ts(); }
        self.save_quiet();
    }

    // finished sessions, sessions whose desktop has appeared, and explanations that are ready
    fn poll_sessions(&mut self, ctx: &egui::Context) {
        let mut i = 0;
        while i < self.sessions.len() {
            let s = &mut self.sessions[i];
            if let Ok(Some(st)) = s.child.try_wait() {
                let s = self.sessions.remove(i);
                self.status = format!("{}: {}", s.title, if s.killed { "disconnected" } else { "session ended" });
                self.last_log = day_log();
                let ended = Ended {
                    // a session the user disconnected is only logged
                    exit: if s.killed { Some(0) } else { st.code() },
                    exit_text: if s.killed { format!("disconnected by the user, {}", st) } else { st.to_string() },
                    server: s.server, title: s.title, gw: s.gw, log: s.log, key: s.key, secs: fmt_duration(s.started.elapsed()),
                };
                let (slot, c) = (self.explained.clone(), ctx.clone());
                self.checking += 1;
                std::thread::spawn(move || { let r = explain(ended); slot.lock().unwrap().push(r); c.request_repaint(); });
                continue;
            }
            if s.shown_at.is_none() && std::fs::read(&s.log).is_ok_and(|b| has(&b, DESKTOP_SHOWN.as_bytes())) { s.shown_at = Some(Instant::now()); }
            if let Some(t) = s.front_until {
                if Instant::now() > t || front::activate(s.child.id()) { s.front_until = None; }
                else { ctx.request_repaint_after(Duration::from_millis(200)); }
            }
            i += 1;
        }
        for r in std::mem::take(&mut *self.explained.lock().unwrap()) {
            self.checking = self.checking.saturating_sub(1);
            if let Some(p) = r {
                self.status.clear();
                self.problems.push(p);
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus); // bring the message to the user
            }
        }
        if !self.sessions.is_empty() || self.checking > 0 { ctx.request_repaint_after(Duration::from_millis(400)); }
    }
}

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 740.0])
            .with_min_inner_size([820.0, 540.0])
            .with_title("rusty-mstsc")
            // macOS: draw our own top bar where the title bar is; the three window buttons stay
            .with_fullsize_content_view(true).with_titlebar_shown(false).with_title_shown(false)
            .with_icon(std::sync::Arc::new(egui::IconData {
                rgba: ICON_RGBA.to_vec(),
                width: 256,
                height: 256,
            })),
        ..Default::default()
    };
    eframe::run_native("rusty-mstsc", opts, Box::new(|cc| {
        ui::setup(&cc.egui_ctx);
        let app = App::new();
        ui::apply_theme(&cc.egui_ctx, app.dark);
        Ok(Box::new(app))
    }))
}