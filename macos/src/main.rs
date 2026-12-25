// rusty-mstsc for macOS: egui GUI + FreeRDP (sdl-freerdp) backend.
// FreeRDP speaks MS-TSGU natively, incl. RD Gateway access token (PAA): /gateway:...,access-token:<TOKEN>
// Secrets go to FreeRDP via /args-from:stdin (not visible in `ps`) and to the macOS Keychain (never to disk).
use eframe::egui::{self, Color32, FontId, RichText};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use chrono::TimeZone;

const VERSION: &str = env!("CARGO_PKG_VERSION");
// the 256 px app icon as raw RGBA: used for the sidebar logo and the window icon
const ICON_RGBA: &[u8] = include_bytes!("../assets/icon-256.rgba");
const GITHUB_URL: &str = "https://github.com/pirate585/rusty-mstsc";
const DEFAULT_UPDATE_SRC: &str = "pirate585/rusty-mstsc";
// palette: warm paper, cobalt for structure, vermilion for signals
const PAPER: Color32 = Color32::from_rgb(245, 242, 236);
const SIDEBAR: Color32 = Color32::from_rgb(234, 228, 216);
const CARD: Color32 = Color32::from_rgb(255, 253, 249);
const EDGE: Color32 = Color32::from_rgb(222, 214, 200);
const INK: Color32 = Color32::from_rgb(33, 29, 25);
const MUTED: Color32 = Color32::from_rgb(128, 118, 105);
const ACCENT: Color32 = Color32::from_rgb(29, 78, 137);
const ACCENT_TINT: Color32 = Color32::from_rgb(220, 230, 243);
const SIGNAL: Color32 = Color32::from_rgb(224, 96, 58);
const LIVE: Color32 = Color32::from_rgb(46, 160, 98);
// thumbnail colour pairs: (paper tint, wave colour)
const THUMBS: [(Color32, Color32); 5] = [
    (Color32::from_rgb(214, 226, 240), Color32::from_rgb(29, 78, 137)),
    (Color32::from_rgb(242, 223, 210), Color32::from_rgb(224, 96, 58)),
    (Color32::from_rgb(214, 234, 225), Color32::from_rgb(38, 120, 92)),
    (Color32::from_rgb(234, 224, 240), Color32::from_rgb(112, 62, 140)),
    (Color32::from_rgb(241, 235, 205), Color32::from_rgb(164, 120, 20)),
];
// credentials and gateways (with their passwords/tokens) live in ONE Keychain item, so macOS asks for access once
const KC_SVC: &str = "rusty-mstsc";
const KC_ACCT: &str = "secrets";
const KC_RDP_OLD: &str = "rusty-mstsc-rdp"; // pre-vault items, migrated on first run
const KC_GW_OLD: &str = "rusty-mstsc-gateway";
const SEP: char = '\u{1f}';

const RES: [(u32, u32); 8] = [(640, 480), (800, 600), (1024, 768), (1280, 720), (1280, 1024), (1366, 768), (1600, 900), (1920, 1080)];
const BPP: [u32; 4] = [15, 16, 24, 32];
const COLORS: [&str; 4] = ["High Color (15 bit)", "High Color (16 bit)", "True Color (24 bit)", "Highest Quality (32 bit)"];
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
enum Section { Favorites, Devices, Credentials, Gateways }

#[derive(Clone, Copy, PartialEq)]
enum Tab { General, Display, Devices, Experience, Advanced }
const TABS: [(Tab, &str); 5] = [
    (Tab::General, "General"), (Tab::Display, "Display"), (Tab::Devices, "Devices & Audio"),
    (Tab::Experience, "Experience"), (Tab::Advanced, "Advanced"),
];

#[derive(Clone, Copy, PartialEq)]
enum Del { Host(usize), Cred(u64), Gw(u64) }

#[derive(Clone, Copy, PartialEq)]
enum Link { HostCred, HostGw } // a credential/gateway being added from the Configure PC window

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
            last_connected: 0,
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
        }
    }
}

struct HostEdit { idx: Option<usize>, h: Host, tab: Tab }
struct CredEdit { id: Option<u64>, c: Cred }
struct GwEdit { id: Option<u64>, g: Gateway }

struct CredPrompt { idx: usize, user: String, pass: String, need_gw: bool, gw_user: String, gw_pass: String, save: bool }

// data from the old config/Keychain layout, converted once by migrate()
#[derive(Default)]
struct Legacy {
    hist: Vec<(String, String, String)>,        // server, user, gateway host
    gw: Option<(String, usize, bool, String)>,  // gateway host, logon, bypass, user
    gw_secret: Option<(String, String)>,        // token, password
    rdp: Vec<(String, String, String)>,         // host, user, password
    old_items: Vec<(&'static str, String)>,     // pre-vault Keychain items, deleted after migration
}

struct Session { child: Child, server: String, user: String, log: PathBuf, front_until: Option<Instant>, started: Instant, killed: bool }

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
    upd: Arc<Mutex<Option<(String, String)>>>,
    upd_prompt: Option<(String, String)>,
    upd_result: Arc<Mutex<Option<Result<PathBuf, String>>>>,
    upd_busy: bool,
    upd_manual: bool,
    sessions: Vec<Session>,
    last_log: PathBuf,
    vault_saved: String,
    vault_locked: bool, // Keychain read failed: never overwrite the item
    pending_link: Option<Link>, // set while a credential/gateway is added from the Configure PC window
    sort_by: SortBy,
    sort_desc: bool,
    shown_order: Vec<usize>, // devices in the order they are listed (used by Move up / Move down)
    multi: std::collections::BTreeSet<usize>, // every selected device (the Devices tab's selection)
    confirm_batch: Option<Vec<usize>>,
    band_origin: Option<egui::Pos2>, // start of a drag-to-select rectangle
    band_active: bool,
    band_empty: bool, // the drag started on empty space, so a plain click there clears the selection
    dropped: Option<String>,   // a session that ended unexpectedly; offers Reconnect
    show_sessions: bool,
    edit_defaults: Option<Host>,
    defaults: Host,            // settings for new devices (saved in config.txt)
    logo: Option<egui::TextureHandle>, // the app icon shown at the top of the sidebar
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
fn log_path(slot: usize) -> PathBuf {
    let d = dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")).join("Library/Logs/rusty-mstsc");
    let _ = std::fs::create_dir_all(&d);
    d.join(if slot == 0 { "freerdp.log".to_string() } else { format!("freerdp-{}.log", slot + 1) })
}
// last few ERROR lines of the FreeRDP log (trimmed of timestamp/pid noise)
fn tail_errors(p: &PathBuf) -> String {
    let t = std::fs::read_to_string(p).unwrap_or_default();
    let v: Vec<&str> = t.lines().filter(|l| l.contains("[ERROR]")).collect();
    v[v.len().saturating_sub(3)..].iter().map(|l| l.splitn(2, "] [").nth(1).map(|x| format!("[{}", x)).unwrap_or_else(|| l.to_string()))
        .collect::<Vec<_>>().join("\n")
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
// newest non-draft, non-prerelease release in a GitHub release list (or a single release object) that has a macOS download
fn pick_mac_release(body: &str) -> Option<(Vec<u32>, String)> {
    // each release starts at its "tag_name" and runs up to the next one (its draft/prerelease flags and assets sit inside)
    let starts: Vec<usize> = body.match_indices("\"tag_name\"").map(|(i, _)| i).collect();
    let mut best: Option<(Vec<u32>, String)> = None;
    for (k, &s) in starts.iter().enumerate() {
        let seg = &body[s..starts.get(k + 1).copied().unwrap_or(body.len())];
        if bool_key(seg, "draft", true) || bool_key(seg, "prerelease", true) { continue; }
        let Some(tag) = json_strs(seg, "tag_name").into_iter().next() else { continue };
        let has_mac = json_strs(seg, "name").iter().any(|n| { let n = n.to_lowercase(); n.contains("macos") && (n.ends_with(".dmg") || n.ends_with(".zip")) });
        if !has_mac { continue; }
        let v = ver_parts(&tag);
        if best.as_ref().map_or(true, |b| v > b.0) { best = Some((v, tag)); }
    }
    best
}
fn check_update(src: String, slot: Arc<Mutex<Option<(String, String)>>>) {
    // owner/repo: read the recent release list, not just "latest", because the newest release may be Windows-only
    let repo = if src.starts_with("http") { None } else { Some(src.clone()) };
    let url = match &repo {
        Some(r) => format!("https://api.github.com/repos/{}/releases?per_page=30", r),
        None => src,
    };
    let Some(body) = curl_text(&url) else { return };
    let Some((v, tag)) = pick_mac_release(&body) else { return };
    if v > ver_parts(VERSION) {
        let page = match &repo {
            Some(r) => format!("https://github.com/{}/releases/tag/{}", r, tag),
            None => format!("{}/releases", GITHUB_URL),
        };
        *slot.lock().unwrap() = Some((tag.trim_start_matches('v').to_string(), page));
    }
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

// the Small..Full Screen slider: the theme's rail colour matches the card, so draw it with a visible rail and trail
fn size_slider(ui: &mut egui::Ui, value: &mut u32) {
    ui.scope(|ui| {
        let v = ui.visuals_mut();
        v.slider_trailing_fill = true;
        v.selection.bg_fill = ACCENT;
        v.widgets.inactive.bg_fill = Color32::from_rgb(222, 214, 200);
        v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, MUTED);
        ui.add(egui::Slider::new(value, 0..=8).show_value(false));
    });
}

// 1:05 or 1:02:05 for the time a session has been open
fn fmt_duration(d: Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60) } else { format!("{:02}:{:02}", s / 60, s % 60) }
}

// Escape closes a dialog; while a dropdown is open, Escape only closes the dropdown
fn esc_pressed(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !ctx.memory(|m| m.any_popup_open())
}

// the theme: warm paper, cobalt for structure, vermilion for signals (favourites, selection, live sessions)
fn apply_theme(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    let mut v = egui::Visuals::light();
    v.panel_fill = PAPER;
    v.window_fill = CARD;
    v.window_stroke = egui::Stroke::new(1.0_f32, EDGE);
    v.window_corner_radius = egui::CornerRadius::same(14);
    v.menu_corner_radius = egui::CornerRadius::same(10);
    v.extreme_bg_color = CARD;
    v.faint_bg_color = Color32::from_rgb(240, 236, 228);
    v.override_text_color = Some(INK);
    v.hyperlink_color = ACCENT;
    v.selection.bg_fill = ACCENT_TINT;
    v.selection.stroke = egui::Stroke::new(1.0_f32, ACCENT);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = egui::CornerRadius::same(9);
    }
    v.widgets.inactive.bg_fill = CARD;
    v.widgets.inactive.weak_bg_fill = CARD;
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, EDGE);
    v.widgets.hovered.bg_fill = ACCENT_TINT;
    v.widgets.hovered.weak_bg_fill = ACCENT_TINT;
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT);
    v.widgets.active.bg_fill = ACCENT;
    v.widgets.active.weak_bg_fill = ACCENT;
    v.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, Color32::WHITE);
    style.visuals = v;
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    style.spacing.window_margin = egui::Margin::same(14);
    use egui::{FontFamily, FontId, TextStyle};
    style.text_styles.insert(TextStyle::Heading, FontId::new(22.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Button, FontId::new(14.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Small, FontId::new(12.0, FontFamily::Proportional));
    style.text_styles.insert(TextStyle::Monospace, FontId::new(12.5, FontFamily::Monospace));
    ctx.set_style(style);
}

// a sidebar entry with a signal-coloured bar when selected and a count on the right
fn nav_item(ui: &mut egui::Ui, label: &str, count: usize, selected: bool) -> bool {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.0), egui::Sense::click());
    let p = ui.painter().clone();
    if selected {
        p.rect_filled(rect, 9.0, CARD);
        p.rect_filled(egui::Rect::from_min_size(rect.left_top() + egui::vec2(0.0, 9.0), egui::vec2(3.0, rect.height() - 18.0)), 2.0, SIGNAL);
    } else if resp.hovered() {
        p.rect_filled(rect, 9.0, Color32::from_rgba_unmultiplied(70, 52, 24, 14));
    }
    p.text(egui::pos2(rect.left() + 16.0, rect.center().y), egui::Align2::LEFT_CENTER, label, FontId::proportional(14.5), if selected { ACCENT } else { INK });
    p.text(egui::pos2(rect.right() - 12.0, rect.center().y), egui::Align2::RIGHT_CENTER, count.to_string(), FontId::proportional(12.5), MUTED);
    resp.clicked()
}

// centred message with one primary action; returns true when the action is clicked
fn empty_state(ui: &mut egui::Ui, msg: &str, action: &str) -> bool {
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        ui.add_space(70.0);
        ui.label(RichText::new(msg).size(15.0).color(MUTED));
        ui.add_space(14.0);
        clicked = ui.add(egui::Button::new(RichText::new(action).color(Color32::WHITE)).fill(ACCENT)).clicked();
    });
    clicked
}

// paints the little wallpaper-style thumbnail; the colour is derived from the name so each device looks distinct
fn paint_thumb(p: &egui::Painter, r: egui::Rect, seed: &str) {
    let h = seed.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let (base, wave) = THUMBS[(h % THUMBS.len() as u32) as usize];
    p.rect_filled(r, 10.0, base);
    let clipped = p.with_clip_rect(r);
    for k in 0..3u32 {
        let pts: Vec<egui::Pos2> = (0..=24).map(|s| {
            let t = s as f32 / 24.0;
            let x = r.left() + t * r.width();
            let y = r.top() + r.height() * (0.35 + 0.15 * k as f32) + (t * 6.0 + k as f32).sin() * r.height() * 0.12;
            egui::pos2(x, y)
        }).collect();
        let alpha = 200 - (k as u8) * 60;
        clipped.add(egui::Shape::line(pts, egui::Stroke::new(3.0_f32, Color32::from_rgba_unmultiplied(wave.r(), wave.g(), wave.b(), alpha))));
    }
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
        a.push("/smart-sizing".into());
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
            sessions: vec![], last_log: log_path(0), vault_saved: String::new(), vault_locked: false,
            pending_link: None,
            sort_by: SortBy::Name, sort_desc: false, shown_order: vec![],
            multi: Default::default(), confirm_batch: None, band_origin: None, band_active: false, band_empty: false, dropped: None, show_sessions: false, edit_defaults: None, defaults: Host::default(), logo: None,
        };
        let mut lg = Legacy::default();
        a.cfg_load(&mut lg);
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
        o += &format!("defaults={}\n", self.defaults.to_line());
        o += &format!("update={}\n", self.update_src);
        let p = cfg_path();
        let wrote = std::fs::write(&p, o).is_ok();
        if wrote { private_file(&p); }
        self.vault_save() && wrote
    }
    fn save_quiet(&mut self) {
        if !self.cfg_save() { self.status = "Could not save to disk or Keychain".into(); }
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
                self.status = "Keychain access denied: saved credentials not loaded".into();
            }
            Ok(Some(t)) => {
                let unknown = self.vault_parse(&t, lg);
                if unknown > 0 {
                    // never overwrite data this version does not understand
                    self.vault_locked = true;
                    self.status = format!("{} saved entries could not be read; Keychain left unchanged", unknown);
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

    fn subtitle(&self) -> String {
        match self.section {
            Section::Credentials => format!("{} saved", self.creds.len()),
            Section::Gateways => format!("{} gateways", self.gws.len()),
            _ => format!("{} devices, {} favorites, {} connected now",
                self.hosts.len(), self.hosts.iter().filter(|h| h.fav).count(), self.sessions.len()),
        }
    }

    // ---------- device actions ----------
    fn open_host_edit(&mut self, idx: Option<usize>) {
        let h = idx.and_then(|i| self.hosts.get(i).cloned()).unwrap_or_else(|| self.fresh_host());
        self.edit_host = Some(HostEdit { idx, h, tab: Tab::General });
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
        self.status = if self.cfg_save() { "Saved".into() } else { "Could not save to disk or Keychain".into() };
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
        self.status = if std::fs::write(&path, rdp_text(&h, &user, gw.as_ref())).is_ok() {
            format!("Exported {} (password and gateway token not included)", base)
        } else {
            "Export failed".into()
        };
    }
    // reads a .rdp file into a new device (and a credential for its user name)
    // kept for a future Import entry point; the header button was removed
    #[allow(dead_code)]
    fn import_rdp(&mut self) {
        let Some(p) = rfd::FileDialog::new().add_filter("RDP files", &["rdp"]).pick_file() else { return };
        let Ok(b) = std::fs::read(&p) else { self.status = "Cannot read file".into(); return };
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
        if server.is_empty() { self.status = "No 'full address' in that file".into(); return; }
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
        let link = self.pending_link.take();
        match id.and_then(|i| self.creds.iter().position(|x| x.id == i)) {
            Some(p) => { c.id = self.creds[p].id; self.creds[p] = c; }
            None => {
                c.id = self.new_id();
                let new_id = c.id;
                self.creds.push(c);
                // created from a device's Configure window: select it there
                if link == Some(Link::HostCred) {
                    if let Some(e) = self.edit_host.as_mut() { e.h.cred = Some(new_id); }
                }
            }
        }
        self.status = if self.cfg_save() { "Credential saved".into() } else { "Could not save to the Keychain".into() };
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
        let link = self.pending_link.take();
        match id.and_then(|i| self.gws.iter().position(|x| x.id == i)) {
            Some(p) => { g.id = self.gws[p].id; self.gws[p] = g; }
            None => {
                g.id = self.new_id();
                let new_id = g.id;
                self.gws.push(g);
                if link == Some(Link::HostGw) {
                    if let Some(e) = self.edit_host.as_mut() { e.h.gw = Some(new_id); }
                }
            }
        }
        self.status = if self.cfg_save() { "Gateway saved".into() } else { "Could not save to the Keychain".into() };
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
        if h.name.trim().is_empty() { self.status = "This device has no PC name".into(); return; }
        let cred = self.cred_by(h.cred).cloned();
        let gw = self.gw_by(h.gw).cloned().map(|g| resolved_gw(&self.creds, &g));
        if let Some(g) = &gw {
            if g.host.trim().is_empty() { self.status = format!("Gateway \"{}\" has no server name: fix it under Gateways", g.name); return; }
            if g.logon == 2 && g.token.trim().is_empty() { self.status = format!("Gateway \"{}\" has no access token: fix it under Gateways", g.name); return; }
            if g.logon == 3 && g.cred.is_none() { self.status = format!("Gateway \"{}\" has no saved credential: fix it under Gateways", g.name); return; }
        }
        let need_user = cred.as_ref().map_or(true, |c| c.user.is_empty() || c.pass.is_empty());
        let need_gw = gw.as_ref().map_or(false, |g| (g.logon == 1 || g.logon == 3) && (g.user.is_empty() || g.pass.is_empty()));
        if need_user || need_gw {
            self.cred_prompt = Some(CredPrompt {
                idx,
                user: cred.as_ref().map(|c| c.user.clone()).unwrap_or_default(),
                pass: cred.as_ref().map(|c| c.pass.clone()).unwrap_or_default(),
                need_gw,
                gw_user: gw.as_ref().map(|g| g.user.clone()).unwrap_or_default(),
                gw_pass: gw.as_ref().map(|g| g.pass.clone()).unwrap_or_default(),
                save: false,
            });
            self.status = "Enter credentials to connect".into();
            return;
        }
        let Some(c) = cred else { return };
        self.launch(idx, c.user, c.pass, gw);
    }

    fn fresh_host(&self) -> Host {
        Host { name: String::new(), friendly: String::new(), cred: None, gw: None, fav: false, last_connected: 0, ..self.defaults.clone() }
    }
    fn open_defaults(&mut self) { self.edit_defaults = Some(self.defaults.clone()); }

    // several devices at once: start those whose credentials are saved, list the ones that need a password
    fn connect_many(&mut self, idx: Vec<usize>) {
        let before = self.sessions.len();
        let mut skipped: Vec<String> = vec![];
        for i in idx {
            let name = self.hosts.get(i).map(|h| h.name.trim().to_string()).unwrap_or_default();
            self.connect(i);
            if self.cred_prompt.take().is_some() { skipped.push(name); }
        }
        let started = self.sessions.len().saturating_sub(before);
        if started == 0 && skipped.is_empty() { return; } // keep the message connect() set
        let mut msg = format!("Started {} session(s)", started);
        if !skipped.is_empty() { msg += &format!(". Needs a password, connect these one at a time: {}", skipped.join(", ")); }
        self.status = msg;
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
        let Some(h) = self.hosts.get(p.idx).cloned() else { return };
        let mut gw = self.gw_by(h.gw).cloned().map(|g| resolved_gw(&self.creds, &g));
        if let Some(g) = gw.as_mut() {
            if p.need_gw { g.user = p.gw_user.clone(); g.pass = p.gw_pass.clone(); }
        }
        if p.save {
            // update the device's credential if it is the same user, otherwise make a new one for this device
            let same = self.cred_by(h.cred).filter(|c| c.user.eq_ignore_ascii_case(p.user.trim())).map(|c| c.id);
            match same {
                Some(id) => {
                    if let Some(c) = self.creds.iter_mut().find(|c| c.id == id) { c.pass = clean(&p.pass); c.modified = now_ts(); }
                }
                None => {
                    let name = format!("{}@{}", p.user.trim(), host_of(&h.name));
                    let id = self.add_cred(&name, &p.user, &p.pass);
                    self.hosts[p.idx].cred = Some(id);
                }
            }
            self.save_quiet();
        }
        self.launch(p.idx, p.user, p.pass, gw);
    }

    fn launch(&mut self, idx: usize, user: String, pass: String, gw: Option<Gateway>) {
        let Some(h) = self.hosts.get(idx).cloned() else { return };
        let server = h.name.trim().to_string();
        if self.sessions.iter().any(|s| s.server.eq_ignore_ascii_case(&server) && s.user.eq_ignore_ascii_case(&user)) {
            self.status = format!("Session to {} already running", server);
            return;
        }
        if server.contains(|c: char| c == ',' || c.is_whitespace()) || gw.as_ref().is_some_and(|g| g.host.trim().contains(|c: char| c == ',' || c.is_whitespace())) {
            self.status = "Host names must not contain spaces or commas".into();
            return;
        }
        let Some(bin) = self.find_freerdp() else {
            self.status = "Bundled FreeRDP missing. Build with ./build-app.sh (or brew install freerdp)".into();
            return;
        };
        let args = build_args(&h, &server, &user, &pass, gw.as_ref());
        if args.iter().any(|a| a.contains('\n')) { self.status = "Invalid character (newline) in a field".into(); return; }
        let log = (0..).map(log_path).find(|p| self.sessions.iter().all(|s| &s.log != p)).unwrap();
        let (so, se) = match std::fs::File::create(&log).and_then(|f| { private_file(&log); f.try_clone().map(|g| (f, g)) }) {
            Ok((a, b)) => (Stdio::from(a), Stdio::from(b)),
            Err(_) => (Stdio::null(), Stdio::null()),
        };
        let mut cmd = Command::new(&bin);
        if std::env::var_os("SSL_CERT_FILE").is_none() {
            cmd.env("SSL_CERT_FILE", "/etc/ssl/cert.pem");
        }
        cmd.env("SDL_MAC_BACKGROUND_APP", "1");
        let mut child = match cmd.arg("/args-from:stdin").stdin(Stdio::piped()).stdout(so).stderr(se).spawn() {
            Ok(c) => c,
            Err(e) => { self.status = format!("Cannot start {}: {}", bin.display(), e); return; }
        };
        if let Some(mut si) = child.stdin.take() { let _ = si.write_all((args.join("\n") + "\n").as_bytes()); }
        for s in &mut self.sessions { s.front_until = None; } // only newest takes focus
        self.last_log = log.clone();
        if self.dropped.as_deref().is_some_and(|d| d.eq_ignore_ascii_case(&server)) { self.dropped = None; }
        self.sessions.push(Session { child, server: server.clone(), user, log, front_until: Some(Instant::now() + Duration::from_secs(10)), started: Instant::now(), killed: false });
        if let Some(h) = self.hosts.get_mut(idx) { h.last_connected = now_ts(); }
        self.save_quiet();
        self.status = format!("{}: session started", server);
    }

    // ---------- views ----------
    fn host_menu(&mut self, ui: &mut egui::Ui, i: usize) {
        let fav = self.hosts.get(i).map_or(false, |h| h.fav);
        let name = self.hosts.get(i).map(|h| h.name.trim().to_string()).unwrap_or_default();
        let live = self.sessions.iter().position(|s| !s.killed && s.server.eq_ignore_ascii_case(&name));
        if let Some(k) = live {
            if ui.button("Disconnect").clicked() { self.disconnect(k); ui.close_menu(); }
        }
        if ui.button("Connect").clicked() { self.connect(i); ui.close_menu(); }
        ui.separator();
        if ui.button("Configure...").clicked() { self.open_host_edit(Some(i)); ui.close_menu(); }
        if ui.button("Duplicate").clicked() { self.duplicate(i); ui.close_menu(); }
        if ui.button("Export...").clicked() { self.export_host(i); ui.close_menu(); }
        if ui.button(if fav { "Remove from Favorites" } else { "Add to Favorites" }).clicked() {
            if let Some(h) = self.hosts.get_mut(i) { h.fav = !h.fav; }
            self.save_quiet();
            ui.close_menu();
        }
        ui.separator();
        if self.sort_by == SortBy::Manual {
            let pos = self.shown_order.iter().position(|&x| x == i);
            let up = pos.and_then(|p| p.checked_sub(1)).map(|p| self.shown_order[p]);
            let down = pos.and_then(|p| self.shown_order.get(p + 1).copied());
            if ui.add_enabled(up.is_some(), egui::Button::new("Move up")).clicked() {
                if let Some(n) = up { self.swap_hosts(i, n); }
                ui.close_menu();
            }
            if ui.add_enabled(down.is_some(), egui::Button::new("Move down")).clicked() {
                if let Some(n) = down { self.swap_hosts(i, n); }
                ui.close_menu();
            }
            ui.separator();
        }
        if ui.button("Delete...").clicked() { self.confirm_del = Some(Del::Host(i)); ui.close_menu(); }
    }

    // one device card: thumbnail, name, host (monospace), credential, gateway tag, live dot, star and "..." menu
    fn tile(&mut self, ui: &mut egui::Ui, i: usize) -> egui::Rect {
        let h = self.hosts[i].clone();
        let title = if h.friendly.is_empty() { h.name.clone() } else { h.friendly.clone() };
        let sub = match self.cred_by(h.cred) {
            Some(c) if !c.user.is_empty() => c.user.clone(),
            _ => "No credentials".to_string(),
        };
        let gw_name = self.gw_by(h.gw).map(|g| g.name.clone());
        let live = self.sessions.iter().any(|s| s.server.eq_ignore_ascii_case(h.name.trim()));
        let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 84.0), egui::Sense::click());
        let selected = self.multi.contains(&i);
        let hovered = ui.rect_contains_pointer(rect);
        let p = ui.painter().clone();

        // card: a soft shadow underneath, an accent border when selected
        let fill = if selected { Color32::from_rgb(234, 240, 248) } else { CARD };
        let edge = if selected { egui::Stroke::new(1.5_f32, ACCENT) } else if hovered { egui::Stroke::new(1.0_f32, MUTED) } else { egui::Stroke::new(1.0_f32, EDGE) };
        p.rect_filled(rect.translate(egui::vec2(0.0, 2.0)), 12.0, Color32::from_rgba_unmultiplied(70, 52, 24, 16));
        p.rect_filled(rect, 12.0, fill);
        p.rect_stroke(rect, 12.0, edge, egui::StrokeKind::Inside);

        let thumb = egui::Rect::from_min_size(rect.min + egui::vec2(12.0, 10.0), egui::vec2(64.0, 64.0));
        paint_thumb(&p, thumb, &h.name);

        let tx = thumb.right() + 14.0;
        p.text(egui::pos2(tx, rect.top() + 23.0), egui::Align2::LEFT_CENTER, &title, FontId::proportional(15.0), INK);
        let mut y = rect.top() + 43.0;
        if !h.friendly.is_empty() {
            p.text(egui::pos2(tx, y), egui::Align2::LEFT_CENTER, &h.name, FontId::monospace(12.0), MUTED);
            y += 20.0;
        }
        p.text(egui::pos2(tx, y), egui::Align2::LEFT_CENTER, &sub, FontId::proportional(12.5), MUTED);

        // gateway tag, bottom-right
        if let Some(g) = gw_name {
            let galley = p.layout_no_wrap(format!("Gateway: {}", g), FontId::proportional(11.5), ACCENT);
            let size = galley.size() + egui::vec2(16.0, 8.0);
            let tag = egui::Rect::from_min_size(egui::pos2(rect.right() - 14.0 - size.x, rect.bottom() - 14.0 - size.y), size);
            p.rect_filled(tag, size.y / 2.0, ACCENT_TINT);
            p.galley(tag.min + egui::vec2(8.0, 4.0), galley, ACCENT);
        }
        // live dot: a session to this PC is running
        if live { p.circle_filled(egui::pos2(rect.right() - 58.0, rect.top() + 19.0), 4.0, LIVE); }

        // favourite star, on the thumbnail corner (shown on hover, when selected, or when already a favourite)
        if hovered || selected || h.fav {
            let sr = egui::Rect::from_center_size(thumb.left_top() + egui::vec2(8.0, 8.0), egui::vec2(20.0, 20.0));
            let sresp = ui.interact(sr, ui.id().with(("fav", i)), egui::Sense::click());
            let (glyph, col) = if h.fav { ("★", SIGNAL) } else { ("☆", MUTED) };
            p.text(sr.center(), egui::Align2::CENTER_CENTER, glyph, FontId::proportional(15.0), col);
            if sresp.clicked() {
                if let Some(x) = self.hosts.get_mut(i) { x.fav = !h.fav; }
                self.save_quiet();
            }
        }
        // "..." menu, top-right. Always present (fixed id) so an open menu is not closed by hover changes.
        let mr = egui::Rect::from_min_size(rect.right_top() + egui::vec2(-50.0, 8.0), egui::vec2(42.0, 24.0));
        ui.scope_builder(egui::UiBuilder::new().id_salt(("menu", i)).max_rect(mr), |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend); // never wrap the dots onto a second line
            ui.menu_button("•••", |ui| self.host_menu(ui, i));
        });
        resp.context_menu(|ui| self.host_menu(ui, i));
        if resp.clicked() {
            let (cmd, shift) = ui.input(|inp| (inp.modifiers.command, inp.modifiers.shift));
            let pos = self.shown_order.iter().position(|&x| x == i);
            if cmd {
                if !self.multi.remove(&i) { self.multi.insert(i); }
                self.selected = Some(i);
            } else if let (true, Some(p), Some(a)) = (shift, pos, self.selected.and_then(|a| self.shown_order.iter().position(|&x| x == a))) {
                let (lo, hi) = (a.min(p), a.max(p));
                self.multi = self.shown_order[lo..=hi].iter().copied().collect();
            } else {
                self.select_only(i);
            }
        }
        if resp.double_clicked() { self.connect(i); }
        rect
    }

    fn select_only(&mut self, i: usize) {
        self.multi.clear();
        self.multi.insert(i);
        self.selected = Some(i);
    }

    fn modal_open(&self) -> bool {
        self.edit_host.is_some() || self.edit_cred.is_some() || self.edit_gw.is_some()
            || self.cred_prompt.is_some() || self.confirm_del.is_some() || self.confirm_batch.is_some()
            || self.edit_defaults.is_some() || self.show_sessions
    }

    fn delete_batch(&mut self, mut idx: Vec<usize>) {
        idx.sort_unstable();
        idx.dedup();
        for i in idx.into_iter().rev() {
            if i < self.hosts.len() { self.hosts.remove(i); }
        }
        self.multi.clear();
        self.selected = None;
        self.save_quiet();
    }

    fn swap_hosts(&mut self, a: usize, b: usize) {
        self.hosts.swap(a, b);
        let (a_in, b_in) = (self.multi.remove(&a), self.multi.remove(&b));
        if a_in { self.multi.insert(b); }
        if b_in { self.multi.insert(a); }
        if self.selected == Some(a) { self.selected = Some(b); } else if self.selected == Some(b) { self.selected = Some(a); }
        self.save_quiet();
    }

    // drag across the list to select every device the rectangle touches
    fn rubber_band(&mut self, ui: &mut egui::Ui, area: egui::Rect, rects: &[(usize, egui::Rect)]) {
        let (pressed, down, released, pos, origin) = ui.input(|inp| (
            inp.pointer.primary_pressed(), inp.pointer.primary_down(), inp.pointer.primary_released(),
            inp.pointer.interact_pos(), inp.pointer.press_origin(),
        ));
        if pressed {
            self.band_origin = origin.filter(|o| area.contains(*o));
            self.band_active = false;
            self.band_empty = self.band_origin.is_some_and(|o| !rects.iter().any(|(_, r)| r.contains(o)));
        }
        let Some(o) = self.band_origin else { return };
        if released || !down {
            // a click (no drag) on empty space clears the selection
            if released && !self.band_active && self.band_empty {
                self.multi.clear();
                self.selected = None;
            }
            self.band_origin = None;
            self.band_active = false;
            self.band_empty = false;
            return;
        }
        let Some(p) = pos else { return };
        if !self.band_active && (p - o).length() < 5.0 { return; }
        self.band_active = true;
        let band = egui::Rect::from_two_pos(o, p);
        let hits: Vec<usize> = rects.iter().filter(|(_, r)| r.intersects(band)).map(|(i, _)| *i).collect();
        self.selected = hits.first().copied();
        self.multi = hits.into_iter().collect();
        let painter = ui.painter();
        painter.rect_filled(band, 6.0, Color32::from_rgba_unmultiplied(29, 78, 137, 28));
        painter.rect_stroke(band, 6.0, egui::Stroke::new(1.0_f32, ACCENT), egui::StrokeKind::Inside);
        ui.ctx().request_repaint();
    }

    fn devices_view(&mut self, ui: &mut egui::Ui) {
        // batch bar
        if self.multi.len() > 1 {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} selected", self.multi.len())).strong().color(ACCENT));
                if ui.button(format!("Connect {}", self.multi.len())).clicked() {
                    let v: Vec<usize> = self.multi.iter().copied().collect();
                    self.connect_many(v);
                }
                let del = egui::Button::new(RichText::new(format!("Delete {}...", self.multi.len())).color(Color32::WHITE)).fill(SIGNAL);
                if ui.add(del).clicked() { self.confirm_batch = Some(self.multi.iter().copied().collect()); }
                if ui.button("Clear selection").clicked() { self.multi.clear(); }
            });
            ui.add_space(4.0);
        }
        // sort controls: each dropdown sits in the same fixed-height, centred strip so the two line up
        ui.horizontal(|ui| {
            ui.label("Sort by:");
            let mut key = self.sort_by;
            let mut desc = self.sort_desc;
            ui.allocate_ui_with_layout(egui::vec2(150.0, 36.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                egui::ComboBox::from_id_salt("sort_key").selected_text(key.label()).width(150.0).show_ui(ui, |ui| {
                    for k in [SortBy::Name, SortBy::Time, SortBy::Manual] { ui.selectable_value(&mut key, k, k.label()); }
                });
            });
            let manual = self.sort_by == SortBy::Manual;
            ui.allocate_ui_with_layout(egui::vec2(120.0, 36.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if manual { ui.disable(); } // Manual order: Move up / Move down are used instead
                egui::ComboBox::from_id_salt("sort_order")
                    .selected_text(if desc { "Descending" } else { "Ascending" }).width(120.0).show_ui(ui, |ui| {
                        ui.selectable_value(&mut desc, false, "Ascending");
                        ui.selectable_value(&mut desc, true, "Descending");
                    });
            });
            if key != self.sort_by { self.sort_by = key; self.save_quiet(); }
            if desc != self.sort_desc { self.sort_desc = desc; self.save_quiet(); }
        });
        ui.add_space(4.0);

        let q = self.search.trim().to_lowercase();
        let fav_only = self.section == Section::Favorites;
        let mut shown: Vec<usize> = (0..self.hosts.len()).filter(|&i| {
            let h = &self.hosts[i];
            (!fav_only || h.fav)
                && (q.is_empty() || h.name.to_lowercase().contains(&q) || h.friendly.to_lowercase().contains(&q))
        }).collect();
        match self.sort_by {
            SortBy::Name => shown.sort_by_key(|&i| {
                let h = &self.hosts[i];
                if h.friendly.is_empty() { h.name.to_lowercase() } else { h.friendly.to_lowercase() }
            }),
            SortBy::Time => shown.sort_by_key(|&i| self.hosts[i].last_connected),
            SortBy::Manual => {}
        }
        if self.sort_desc && self.sort_by != SortBy::Manual { shown.reverse(); }
        self.shown_order = shown.clone();

        // shortcuts: Cmd+A selects all, Delete/Backspace deletes the selection, Escape clears it,
        // Enter connects the selection. Ignored while a text box has focus or a dialog is open.
        if !self.modal_open() && ui.ctx().memory(|m| m.focused().is_none()) {
            let (select_all, delete, clear, enter) = ui.input_mut(|inp| (
                inp.consume_key(egui::Modifiers::COMMAND, egui::Key::A),
                inp.consume_key(egui::Modifiers::NONE, egui::Key::Delete) | inp.consume_key(egui::Modifiers::NONE, egui::Key::Backspace),
                inp.consume_key(egui::Modifiers::NONE, egui::Key::Escape),
                inp.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            ));
            if select_all {
                self.multi = shown.iter().copied().collect();
                self.selected = shown.first().copied();
            }
            if clear { self.multi.clear(); }
            if delete && !self.multi.is_empty() { self.confirm_batch = Some(self.multi.iter().copied().collect()); }
            if enter {
                let v: Vec<usize> = if self.multi.is_empty() { self.selected.into_iter().collect() } else { self.multi.iter().copied().collect() };
                if v.len() == 1 { self.connect(v[0]); } else if v.len() > 1 { self.connect_many(v); }
            }
        }
        if shown.is_empty() {
            ui.add_space(16.0);
            let msg = if fav_only {
                "No favorites yet. Click the star on a device to add it here."
            } else if self.hosts.is_empty() {
                "No saved devices yet. Click + to add one."
            } else {
                "Nothing matches the search."
            };
            if empty_state(ui, msg, "Add device") { self.open_host_edit(None); }
            return;
        }
        let mut rects: Vec<(usize, egui::Rect)> = vec![];
        let area = egui::ScrollArea::vertical().drag_to_scroll(false).show(ui, |ui| {
            for pair in shown.chunks(2) {
                ui.columns(2, |cols| {
                    for (c, &i) in pair.iter().enumerate() {
                        let r = self.tile(&mut cols[c], i);
                        rects.push((i, r));
                    }
                });
            }
        }).inner_rect;
        self.rubber_band(ui, area, &rects);
    }

    fn credentials_view(&mut self, ui: &mut egui::Ui) {
        if self.creds.is_empty() {
            ui.add_space(16.0);
            if empty_state(ui, "No credentials yet. Add one, then choose it in a device's Configure window.", "Add credential") { self.open_cred_edit(None); }
            return;
        }
        let (mut edit, mut del): (Option<u64>, Option<u64>) = (None, None);
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("creds_grid").striped(true).spacing([18.0, 8.0]).show(ui, |ui| {
                ui.label(RichText::new("Name").strong());
                ui.label(RichText::new("User name").strong());
                ui.label(RichText::new("Last modified").strong());
                ui.label("");
                ui.label("");
                ui.end_row();
                for c in &self.creds {
                    ui.label(c.name.as_str());
                    ui.label(c.user.as_str());
                    ui.label(fmt_ts(c.modified));
                    if ui.button("Edit...").clicked() { edit = Some(c.id); }
                    if ui.button("Delete...").clicked() { del = Some(c.id); }
                    ui.end_row();
                }
            });
        });
        if let Some(id) = edit { self.open_cred_edit(Some(id)); }
        if let Some(id) = del { self.confirm_del = Some(Del::Cred(id)); }
    }

    fn gateways_view(&mut self, ui: &mut egui::Ui) {
        if self.gws.is_empty() {
            ui.add_space(16.0);
            if empty_state(ui, "No gateways yet. Add an RD Gateway, then choose it in a device's Configure window.", "Add gateway") { self.open_gw_edit(None); }
            return;
        }
        let (mut edit, mut del): (Option<u64>, Option<u64>) = (None, None);
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("gws_grid").striped(true).spacing([18.0, 8.0]).show(ui, |ui| {
                ui.label(RichText::new("Name").strong());
                ui.label(RichText::new("Server").strong());
                ui.label(RichText::new("Logon").strong());
                ui.label(RichText::new("Last modified").strong());
                ui.label("");
                ui.label("");
                ui.end_row();
                for g in &self.gws {
                    ui.label(g.name.as_str());
                    ui.label(g.host.as_str());
                    let via = if g.logon == 3 { self.cred_by(g.cred).map_or(" (no credential)".to_string(), |c| format!(" ({})", c.name)) } else { String::new() };
                    ui.label(format!("{}{}", LOGON[g.logon.min(3)], via));
                    ui.label(fmt_ts(g.modified));
                    if ui.button("Edit...").clicked() { edit = Some(g.id); }
                    if ui.button("Delete...").clicked() { del = Some(g.id); }
                    ui.end_row();
                }
            });
        });
        if let Some(id) = edit { self.open_gw_edit(Some(id)); }
        if let Some(id) = del { self.confirm_del = Some(Del::Gw(id)); }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Cmd+N new item, Cmd+F search, Cmd+, defaults for new devices
        let (new_item, find, prefs) = ctx.input_mut(|i| (
            i.consume_key(egui::Modifiers::COMMAND, egui::Key::N),
            i.consume_key(egui::Modifiers::COMMAND, egui::Key::F),
            i.consume_key(egui::Modifiers::COMMAND, egui::Key::Comma),
        ));
        if !self.modal_open() {
            if new_item {
                match self.section {
                    Section::Credentials => self.open_cred_edit(None),
                    Section::Gateways => self.open_gw_edit(None),
                    _ => self.open_host_edit(None),
                }
            }
            if find {
                self.section = Section::Devices;
                ctx.memory_mut(|m| m.request_focus(egui::Id::new("search_box")));
            }
            if prefs { self.open_defaults(); }
        }
        let mut i = 0;
        while i < self.sessions.len() {
            let s = &mut self.sessions[i];
            if let Ok(Some(st)) = s.child.try_wait() {
                let e = tail_errors(&s.log);
                let (server, killed, log) = (s.server.clone(), s.killed, s.log.clone());
                let clean_exit = st.success() && e.is_empty();
                self.status = if killed { format!("{}: disconnected", server) }
                    else if clean_exit { format!("{}: session ended", server) }
                    else { format!("{}: session ended ({})\n{}", server, st, e) };
                // an end nobody asked for offers a one-click reconnect
                if !killed && !clean_exit { self.dropped = Some(server); }
                self.last_log = log;
                self.sessions.remove(i);
                continue;
            }
            if let Some(t) = s.front_until {
                if Instant::now() > t || front::activate(s.child.id()) { s.front_until = None; }
                else { ctx.request_repaint_after(Duration::from_millis(200)); }
            }
            i += 1;
        }
        if !self.sessions.is_empty() { ctx.request_repaint_after(Duration::from_millis(500)); }
        if self.upd_prompt.is_none() { self.upd_prompt = self.upd.lock().unwrap().take(); }

        egui::TopBottomPanel::bottom("bottom").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if self.sessions.is_empty() {
                    ui.colored_label(MUTED, "●");
                } else if ui.button(RichText::new(format!("● {} live", self.sessions.len())).color(LIVE)).on_hover_text("See live sessions and disconnect them").clicked() {
                    self.show_sessions = true;
                }
                if !self.status.is_empty() { ui.add(egui::Label::new(self.status.clone()).wrap()); }
            });
            ui.horizontal(|ui| {
                ui.label(format!("rusty-mstsc v{}", VERSION));
                ui.hyperlink_to("GitHub", GITHUB_URL);
                if self.last_log.exists() && ui.button("Open log").clicked() { let _ = Command::new("open").arg(&self.last_log).spawn(); }
                if let Some(server) = self.dropped.clone() {
                    ui.colored_label(SIGNAL, format!("{} dropped", server));
                    if ui.button(format!("Reconnect {}", server)).clicked() {
                        self.dropped = None;
                        if let Some(i) = self.hosts.iter().position(|h| h.name.trim().eq_ignore_ascii_case(&server)) { self.connect(i); }
                    }
                    if ui.small_button("Dismiss").clicked() { self.dropped = None; }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let sel = self.selected.filter(|&i| i < self.hosts.len());
                    let connect = egui::Button::new(RichText::new("Connect").color(Color32::WHITE)).fill(ACCENT).min_size(egui::vec2(90.0, 26.0));
                    if ui.add_enabled(sel.is_some(), connect).clicked() {
                        if self.multi.len() > 1 {
                            let v: Vec<usize> = self.multi.iter().copied().collect();
                            self.connect_many(v);
                        } else if let Some(i) = sel { self.connect(i); }
                    }
                });
            });
        });

        if self.logo.is_none() {
            let img = egui::ColorImage::from_rgba_unmultiplied([256, 256], ICON_RGBA);
            self.logo = Some(ctx.load_texture("logo", img, egui::TextureOptions::LINEAR));
        }

        // left navigation
        egui::SidePanel::left("nav").exact_width(200.0).resizable(false)
            .frame(egui::Frame::default().fill(SIDEBAR).inner_margin(egui::Margin::same(14)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(logo) = &self.logo {
                        ui.add(egui::Image::new((logo.id(), egui::vec2(26.0, 26.0))));
                    }
                    ui.label(RichText::new("rusty-mstsc").size(16.0).strong().color(INK));
                });
                ui.add_space(20.0);
                let fav = self.hosts.iter().filter(|h| h.fav).count();
                let items = [
                    (Section::Favorites, "Favorites", fav),
                    (Section::Devices, "Devices", self.hosts.len()),
                    (Section::Credentials, "Credentials", self.creds.len()),
                    (Section::Gateways, "Gateways", self.gws.len()),
                ];
                for (s, label, n) in items {
                    if nav_item(ui, label, n, self.section == s) { self.section = s; }
                }
                ui.add_space(16.0);
                if ui.button("Defaults for new devices").on_hover_text("Cmd+,").clicked() { self.open_defaults(); }
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let title = match self.section {
                    Section::Favorites => "Favorites",
                    Section::Devices => "Saved Devices",
                    Section::Credentials => "Credentials",
                    Section::Gateways => "Gateways",
                };
                ui.vertical(|ui| {
                    ui.heading(title);
                    ui.label(RichText::new(self.subtitle()).small().color(MUTED));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let add_label = match self.section { Section::Credentials => "Add credential", Section::Gateways => "Add gateway", _ => "Add device" };
                    if ui.add(egui::Button::new(RichText::new(add_label).color(Color32::WHITE)).fill(ACCENT)).clicked()
                    {
                        match self.section {
                            Section::Credentials => self.open_cred_edit(None),
                            Section::Gateways => self.open_gw_edit(None),
                            _ => self.open_host_edit(None),
                        }
                    }
                    if matches!(self.section, Section::Devices | Section::Favorites) {
                        ui.add(egui::TextEdit::singleline(&mut self.search).id(egui::Id::new("search_box")).hint_text("Search").desired_width(180.0));
                    }
                });
            });
            ui.separator();
            match self.section {
                Section::Credentials => self.credentials_view(ui),
                Section::Gateways => self.gateways_view(ui),
                _ => self.devices_view(ui),
            }
        });

        // live sessions: see them, disconnect one or all
        if self.show_sessions {
            let mut show = true;
            let mut kill: Option<usize> = None;
            let mut kill_all = false;
            egui::Window::new("Live sessions").open(&mut show).collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    if self.sessions.is_empty() { ui.label("No live sessions."); }
                    egui::Grid::new("live_sessions").num_columns(4).spacing([16.0, 8.0]).show(ui, |ui| {
                        for (k, s) in self.sessions.iter().enumerate() {
                            ui.label(RichText::new(&s.server).monospace());
                            ui.label(if s.user.is_empty() { "-" } else { s.user.as_str() });
                            ui.label(fmt_duration(s.started.elapsed()));
                            if ui.add_enabled(!s.killed, egui::Button::new("Disconnect")).clicked() { kill = Some(k); }
                            ui.end_row();
                        }
                    });
                    if self.sessions.len() > 1 && ui.button("Disconnect all").clicked() { kill_all = true; }
                });
            self.show_sessions = show;
            if let Some(k) = kill { self.disconnect(k); }
            if kill_all { for k in 0..self.sessions.len() { self.disconnect(k); } }
        }

        // defaults for new devices (Cmd+,)
        if let Some(mut d) = self.edit_defaults.take() {
            let mut show = true;
            let (mut save, mut cancel) = (false, esc_pressed(ctx));
            egui::Window::new("Defaults for new devices").open(&mut show).collapsible(false).resizable(false)
                .default_width(460.0).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label("New devices start with these settings. Existing devices are not changed.");
                    ui.add_space(6.0);
                    ui.label("Size");
                    ui.horizontal(|ui| {
                        ui.label("Small");
                        size_slider(ui, &mut d.res);
                        ui.label("Full Screen");
                    });
                    ui.checkbox(&mut d.multimon, "Use all my monitors for the remote session");
                    ui.add_space(6.0);
                    ui.label("Colors");
                    egui::ComboBox::from_id_salt("def_color").selected_text(COLORS[d.color.min(3)]).show_ui(ui, |ui| {
                        for (i, c) in COLORS.iter().enumerate() { ui.selectable_value(&mut d.color, i, *c); }
                    });
                    ui.add_space(6.0);
                    ui.label("Remote audio");
                    egui::ComboBox::from_id_salt("def_audio").selected_text(AUDIO[d.audio.min(2)]).show_ui(ui, |ui| {
                        for (i, c) in AUDIO.iter().enumerate() { ui.selectable_value(&mut d.audio, i, *c); }
                    });
                    ui.label("Apply Windows key combinations:");
                    egui::ComboBox::from_id_salt("def_keyb").selected_text(KEYB[d.keyb.min(2)]).show_ui(ui, |ui| {
                        for (i, c) in KEYB.iter().enumerate() { ui.selectable_value(&mut d.keyb, i, *c); }
                    });
                    ui.label("Local devices and resources:");
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut d.printers, "Printers");
                        ui.checkbox(&mut d.clipboard, "Clipboard");
                        ui.checkbox(&mut d.drives, "Drives");
                        ui.checkbox(&mut d.smart, "Smart cards");
                    });
                    ui.checkbox(&mut d.recon, "Reconnect if the connection is dropped");
                    ui.label("If server authentication fails:");
                    egui::ComboBox::from_id_salt("def_auth").selected_text(AUTH[d.auth.min(2)]).show_ui(ui, |ui| {
                        for (i, c) in AUTH.iter().enumerate() { ui.selectable_value(&mut d.auth, i, *c); }
                    });
                    ui.separator();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new(RichText::new("Save").color(Color32::WHITE)).fill(ACCENT)).clicked() { save = true; }
                        if ui.button("Cancel").clicked() { cancel = true; }
                    });
                });
            if save { self.defaults = d; self.save_quiet(); self.status = "Defaults saved".into(); }
            else if !cancel && show { self.edit_defaults = Some(d); }
        }

        // Configure PC / Add PC
        if let Some(mut e) = self.edit_host.take() {
            // Enter saves, Escape closes. Ignored while a dropdown is open or a nested editor is on top.
            let nested = self.edit_cred.is_some() || self.edit_gw.is_some();
            let popup_open = ctx.memory(|m| m.any_popup_open());
            let (key_enter, key_esc) = if nested || popup_open { (false, false) } else {
                ctx.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)))
            };
            let (mut save, mut cancel, mut open) = (key_enter, key_esc, true);
            let (mut want_cred, mut want_gw) = (false, false);
            let creds = self.creds.clone();
            let gws = self.gws.clone();
            egui::Window::new(if e.idx.is_some() { "Configure PC" } else { "Add PC" })
                .open(&mut open).collapsible(false).resizable(false).default_width(540.0)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    egui::Grid::new("pc_name").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                        ui.label("PC name:");
                        ui.add(egui::TextEdit::singleline(&mut e.h.name).desired_width(380.0));
                        ui.end_row();
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        for (t, n) in TABS { ui.selectable_value(&mut e.tab, t, n); }
                    });
                    ui.separator();
                    match e.tab {
                        Tab::General => {
                            egui::Grid::new("general").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
                                ui.label("Friendly name:");
                                ui.add(egui::TextEdit::singleline(&mut e.h.friendly).hint_text("Optional").desired_width(300.0));
                                ui.end_row();

                                ui.label("Credentials:");
                                let cl = creds.iter().find(|c| Some(c.id) == e.h.cred).map_or("Ask when required".to_string(), |c| c.name.clone());
                                egui::ComboBox::from_id_salt("cred_pick").selected_text(cl).width(300.0).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut e.h.cred, None, "Ask when required");
                                    for c in &creds { ui.selectable_value(&mut e.h.cred, Some(c.id), c.name.as_str()); }
                                    ui.separator();
                                    if ui.selectable_label(false, "Add credential...").clicked() { want_cred = true; }
                                });
                                ui.end_row();

                                ui.label("Gateway:");
                                let gl = gws.iter().find(|g| Some(g.id) == e.h.gw).map_or("None".to_string(), |g| g.name.clone());
                                ui.horizontal(|ui| {
                                egui::ComboBox::from_id_salt("gw_pick").selected_text(gl).width(300.0).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut e.h.gw, None, "None");
                                    for g in &gws { ui.selectable_value(&mut e.h.gw, Some(g.id), g.name.as_str()); }
                                    ui.separator();
                                    if ui.selectable_label(false, "Add gateway...").clicked() { want_gw = true; }
                                });
                                if ui.button("+ Add gateway").clicked() { want_gw = true; }
                                });
                                ui.end_row();
                            });
                            ui.add_space(8.0);
                            ui.checkbox(&mut e.h.recon, "Reconnect if the connection is dropped");
                            ui.checkbox(&mut e.h.admin, "Connect to an admin session");
                        }
                        Tab::Display => {
                            ui.label("Choose the size of your remote desktop. Drag the slider all the way to the right to use the full screen.");
                            ui.horizontal(|ui| {
                                ui.label("Small");
                                size_slider(ui, &mut e.h.res);
                                ui.label("Large");
                            });
                            ui.label(if e.h.res >= 8 { "Full Screen".to_string() } else { format!("{} by {} pixels", RES[e.h.res as usize].0, RES[e.h.res as usize].1) });
                            ui.checkbox(&mut e.h.multimon, "Use all my monitors for the remote session");
                            ui.add_space(8.0);
                            ui.label("Colors");
                            egui::ComboBox::from_id_salt("color").selected_text(COLORS[e.h.color.min(3)]).show_ui(ui, |ui| {
                                for (i, c) in COLORS.iter().enumerate() { ui.selectable_value(&mut e.h.color, i, *c); }
                            });
                            ui.add_space(8.0);
                            ui.checkbox(&mut e.h.bar, "Display the connection bar when I use the full screen");
                        }
                        Tab::Devices => {
                            ui.label("Remote audio");
                            egui::ComboBox::from_id_salt("audio").selected_text(AUDIO[e.h.audio.min(2)]).show_ui(ui, |ui| {
                                for (i, c) in AUDIO.iter().enumerate() { ui.selectable_value(&mut e.h.audio, i, *c); }
                            });
                            ui.add_space(8.0);
                            ui.label("Apply Windows key combinations:");
                            egui::ComboBox::from_id_salt("keyb").selected_text(KEYB[e.h.keyb.min(2)]).show_ui(ui, |ui| {
                                for (i, c) in KEYB.iter().enumerate() { ui.selectable_value(&mut e.h.keyb, i, *c); }
                            });
                            ui.add_space(8.0);
                            ui.label("Local devices and resources:");
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut e.h.printers, "Printers");
                                ui.checkbox(&mut e.h.clipboard, "Clipboard");
                                ui.checkbox(&mut e.h.drives, "Drives");
                                ui.checkbox(&mut e.h.smart, "Smart cards");
                            });
                        }
                        Tab::Experience => {
                            ui.label("Choose your connection speed to optimize performance.");
                            let old = e.h.perf;
                            egui::ComboBox::from_id_salt("perf").selected_text(PERF[e.h.perf.min(6)]).show_ui(ui, |ui| {
                                for (i, c) in PERF.iter().enumerate() { ui.selectable_value(&mut e.h.perf, i, *c); }
                            });
                            if e.h.perf != old { e.h.feats = PRESETS[e.h.perf.min(6)]; }
                            for i in 0..6 { ui.checkbox(&mut e.h.feats[i], FEATS[i]); }
                            ui.add_space(8.0);
                            ui.checkbox(&mut e.h.bmp, "Persistent bitmap caching");
                        }
                        Tab::Advanced => {
                            ui.label("If server authentication fails:");
                            egui::ComboBox::from_id_salt("auth").selected_text(AUTH[e.h.auth.min(2)]).show_ui(ui, |ui| {
                                for (i, c) in AUTH.iter().enumerate() { ui.selectable_value(&mut e.h.auth, i, *c); }
                            });
                        }
                    }
                    ui.separator();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Save").clicked() { save = true; }
                        if ui.button("Cancel").clicked() { cancel = true; }
                    });
                });
            // "Add credential..." / "Add gateway..." open their editor on top; this window stays open
            let mut keep = !cancel && open;
            if save && !e.h.name.trim().is_empty() {
                keep = false;
                let (idx, h) = (e.idx, e.h.clone());
                self.commit_host(idx, h);
            } else if save {
                self.status = "Enter the PC name".into();
                keep = true;
            }
            if want_cred || want_gw { keep = true; }
            if keep { self.edit_host = Some(e); }
            if want_cred {
                self.pending_link = Some(Link::HostCred);
                self.open_cred_edit(None);
            }
            if want_gw {
                self.pending_link = Some(Link::HostGw);
                self.open_gw_edit(None);
            }
        }

        // Credential editor
        if let Some(mut e) = self.edit_cred.take() {
            let (mut save, mut cancel, mut open) = (false, esc_pressed(ctx), true);
            egui::Window::new(if e.id.is_some() { "Edit Credential" } else { "Add Credential" })
                .open(&mut open).collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    egui::Grid::new("cred_edit").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
                        ui.label("Name:");
                        ui.add(egui::TextEdit::singleline(&mut e.c.name).hint_text("e.g. Work admin").desired_width(280.0));
                        ui.end_row();
                        ui.label("User name:");
                        ui.add(egui::TextEdit::singleline(&mut e.c.user).desired_width(280.0));
                        ui.end_row();
                        ui.label("Password:");
                        ui.add(egui::TextEdit::singleline(&mut e.c.pass).password(true).desired_width(280.0));
                        ui.end_row();
                    });
                    ui.add_space(4.0);
                    ui.label(RichText::new("Stored in the macOS Keychain. Leave the password empty to be asked when connecting.").small());
                    ui.separator();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Save").clicked() { save = true; }
                        if ui.button("Cancel").clicked() { cancel = true; }
                    });
                });
            if save && !e.c.name.trim().is_empty() && !e.c.user.trim().is_empty() {
                let (id, c) = (e.id, e.c);
                self.commit_cred(id, c);
            } else if save {
                self.status = "Enter a name and user name for the credential".into();
                self.edit_cred = Some(e);
            } else if !cancel && open {
                self.edit_cred = Some(e);
            } else {
                self.pending_link = None;
            }
        }

        // Gateway editor
        if let Some(mut e) = self.edit_gw.take() {
            let (mut save, mut cancel, mut open) = (false, esc_pressed(ctx), true);
            let creds = self.creds.clone();
            egui::Window::new(if e.id.is_some() { "Edit Gateway" } else { "Add Gateway" })
                .open(&mut open).collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    egui::Grid::new("gw_edit").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
                        ui.label("Name:");
                        ui.add(egui::TextEdit::singleline(&mut e.g.name).hint_text("e.g. awseu").desired_width(280.0));
                        ui.end_row();
                        ui.label("Server name:");
                        ui.add(egui::TextEdit::singleline(&mut e.g.host).hint_text("gateway.example.com").desired_width(280.0));
                        ui.end_row();
                        ui.label("Logon method:");
                        egui::ComboBox::from_id_salt("gw_logon").selected_text(LOGON[e.g.logon.min(3)]).width(280.0).show_ui(ui, |ui| {
                            for (i, c) in LOGON.iter().enumerate() { ui.selectable_value(&mut e.g.logon, i, *c); }
                        });
                        ui.end_row();
                        if e.g.logon == 1 {
                            ui.label("User name:");
                            ui.add(egui::TextEdit::singleline(&mut e.g.user).desired_width(280.0));
                            ui.end_row();
                            ui.label("Password:");
                            ui.add(egui::TextEdit::singleline(&mut e.g.pass).password(true).desired_width(280.0));
                            ui.end_row();
                        }
                        if e.g.logon == 2 {
                            ui.label("Access token:");
                            ui.add(egui::TextEdit::singleline(&mut e.g.token).password(true).desired_width(280.0));
                            ui.end_row();
                        }
                        if e.g.logon == 3 {
                            ui.label("Credential:");
                            let cl = creds.iter().find(|c| Some(c.id) == e.g.cred).map_or("Choose...".to_string(), |c| c.name.clone());
                            egui::ComboBox::from_id_salt("gw_cred").selected_text(cl).width(280.0).show_ui(ui, |ui| {
                                ui.selectable_value(&mut e.g.cred, None, "None");
                                for c in &creds { ui.selectable_value(&mut e.g.cred, Some(c.id), c.name.as_str()); }
                            });
                            ui.end_row();
                        }
                    });
                    ui.add_space(6.0);
                    ui.checkbox(&mut e.g.bypass, "Bypass RD Gateway server for local addresses");
                    ui.label(RichText::new("Passwords and tokens are stored in the macOS Keychain.").small());
                    ui.separator();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Save").clicked() { save = true; }
                        if ui.button("Cancel").clicked() { cancel = true; }
                    });
                });
            if save {
                match check_gw(&e.g) {
                    Ok(()) => { let (id, g) = (e.id, e.g); self.commit_gw(id, g); }
                    Err(msg) => { self.status = msg; self.edit_gw = Some(e); }
                }
            } else if !cancel && open {
                self.edit_gw = Some(e);
            } else {
                self.pending_link = None;
            }
        }

        // delete confirmation
        if let Some(d) = self.confirm_del.take() {
            let what = match d {
                Del::Host(i) => format!("the device \"{}\"", self.hosts.get(i).map(|h| h.name.clone()).unwrap_or_default()),
                Del::Cred(id) => format!("the credential \"{}\"", self.cred_by(Some(id)).map(|c| c.name.clone()).unwrap_or_default()),
                Del::Gw(id) => format!("the gateway \"{}\"", self.gw_by(Some(id)).map(|g| g.name.clone()).unwrap_or_default()),
            };
            let note = match d {
                Del::Host(_) => "Its saved settings are removed.",
                _ => "Devices that use it go back to their default setting.",
            };
            let (mut ok, mut cancel) = (false, false);
            egui::Window::new("Confirm delete").collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(format!("Delete {}?", what));
                    ui.label(note);
                    ui.separator();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Delete").clicked() { ok = true; }
                        if ui.button("Cancel").clicked() { cancel = true; }
                    });
                });
            if ok { self.do_delete(d); } else if !cancel { self.confirm_del = Some(d); }
        }

        // batch delete confirmation
        if let Some(idx) = self.confirm_batch.take() {
            let (mut ok, mut cancel) = (false, false);
            let n = idx.len();
            egui::Window::new("Confirm delete").collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(format!("Delete {} devices?", n));
                    ui.label("Their saved settings are removed. Credentials and gateways are kept.");
                    ui.separator();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new(RichText::new("Delete").color(Color32::WHITE)).fill(SIGNAL)).clicked() { ok = true; }
                        if ui.button("Cancel").clicked() { cancel = true; }
                    });
                });
            if ok { self.delete_batch(idx); } else if !cancel { self.confirm_batch = Some(idx); }
        }

        // enter credentials for a connect that is missing them (replaces FreeRDP's native login window)
        if let Some(mut p) = self.cred_prompt.take() {
            let host_name = self.hosts.get(p.idx).map(|h| h.name.clone()).unwrap_or_default();
            let (mut go, mut cancel) = (false, false);
            egui::Window::new("Enter your credentials").collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(format!("Remote computer: {}", host_name));
                    egui::Grid::new("credgrid").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                        ui.label("User name:");
                        ui.add(egui::TextEdit::singleline(&mut p.user).desired_width(260.0));
                        ui.end_row();
                        ui.label("Password:");
                        ui.add(egui::TextEdit::singleline(&mut p.pass).password(true).desired_width(260.0));
                        ui.end_row();
                        if p.need_gw {
                            ui.label("Gateway user:");
                            ui.add(egui::TextEdit::singleline(&mut p.gw_user).desired_width(260.0));
                            ui.end_row();
                            ui.label("Gateway password:");
                            ui.add(egui::TextEdit::singleline(&mut p.gw_pass).password(true).desired_width(260.0));
                            ui.end_row();
                        }
                    });
                    ui.checkbox(&mut p.save, "Save these credentials for this PC");
                    let gw_ok = !p.need_gw || (!p.gw_user.is_empty() && !p.gw_pass.is_empty() && !p.gw_user.contains(',') && !p.gw_pass.contains(','));
                    let valid = !p.user.trim().is_empty() && !p.pass.is_empty() && gw_ok;
                    ui.separator();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add_enabled(valid, egui::Button::new("Connect")).clicked() { go = true; }
                        if ui.button("Cancel").clicked() { cancel = true; }
                    });
                });
            if go {
                self.submit_prompt(p);
            } else if cancel {
                self.status = "Connection cancelled".into();
            } else {
                self.cred_prompt = Some(p);
            }
        }

        // update notice
        if let Some((ver, page)) = self.upd_prompt.clone() {
            let (mut go, mut later) = (false, false);
            egui::Window::new("rusty-mstsc update").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.label(format!("rusty-mstsc {} is available (current {}).", ver, VERSION));
                if self.upd_busy { ui.spinner(); ui.label("Downloading and installing..."); return; }
                if self.upd_manual {
                    ui.label("Install manually, then run in Terminal:");
                    ui.monospace(XATTR_CMD);
                    if ui.button("Copy command").clicked() { ui.ctx().copy_text(XATTR_CMD.into()); }
                    if ui.button("Open release page").clicked() { open_url(&page); }
                } else if ui.button("Update and restart").clicked() { go = true; }
                if ui.button("Later").clicked() { later = true; }
            });
            if go {
                if !self.sessions.is_empty() { self.status = "Close all sessions before updating".into(); }
                else {
                    self.upd_busy = true;
                    let (slot, c, v, p) = (self.upd_result.clone(), ctx.clone(), ver.clone(), page.clone());
                    std::thread::spawn(move || { let r = install_update(&p, &v); *slot.lock().unwrap() = Some(r); c.request_repaint(); });
                }
            }
            if later { self.upd_prompt = None; }
        }
        let done = self.upd_result.lock().unwrap().take();
        match done {
            Some(Ok(app)) => { let _ = Command::new("open").arg("-n").arg(app).spawn(); std::process::exit(0); }
            Some(Err(e)) => { self.upd_busy = false; self.upd_manual = true; self.status = format!("Update failed: {}", e); }
            None => {}
        }
    }
}

fn main() -> eframe::Result<()> {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([940.0, 600.0])
            .with_min_inner_size([760.0, 440.0])
            .with_title("rusty-mstsc")
            .with_icon(std::sync::Arc::new(egui::IconData {
                rgba: ICON_RGBA.to_vec(),
                width: 256,
                height: 256,
            })),
        ..Default::default()
    };
    eframe::run_native("rusty-mstsc", opts, Box::new(|cc| { apply_theme(&cc.egui_ctx); Ok(Box::new(App::new())) }))
}