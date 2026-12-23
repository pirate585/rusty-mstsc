// rusty-mstsc for macOS: egui GUI + FreeRDP (sdl-freerdp) backend.
// FreeRDP speaks MS-TSGU natively, incl. RD Gateway access token (PAA): /gateway:...,access-token:<TOKEN>
// Secrets go to FreeRDP via /args-from:stdin (not visible in `ps`) and to the macOS Keychain (never to disk).
use eframe::egui::{self, Color32, RichText};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const GITHUB_URL: &str = "https://github.com/pirate585/rusty-mstsc";
const DEFAULT_UPDATE_SRC: &str = "pirate585/rusty-mstsc";
// all secrets live in ONE Keychain item, so macOS asks for access once (not once per host)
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
const LOGON: [&str; 3] = ["Allow me to select later", "Ask for password", "Gateway Access Token"];
const CREDSRC: [i32; 3] = [4, 0, 5]; // .rdp gatewaycredentialssource

#[derive(Clone, Copy, PartialEq)]
enum Tab { General, Display, Local, Experience, Advanced }

#[derive(Clone, Default)]
struct Gw { mode: u8, host: String, logon: usize, bypass: bool, user: String, pass: String, token: String } // mode 0 none, 1 use
#[derive(Clone, Default)]
struct Hist { server: String, user: String, gw: String }
#[derive(Clone, Default)]
struct CredPrompt { user: String, pass: String, gw_user: String, gw_pass: String, need_gw: bool }

struct Session { child: Child, server: String, user: String, log: PathBuf, front_until: Option<Instant> }
struct App {
    tab: Tab,
    server: String, user: String, pass: String, save_cred: bool,
    res: u32, multimon: bool, color: usize, bar: bool,
    audio: usize, keyb: usize, printers: bool, clipboard: bool, drives: bool, smart: bool,
    perf: usize, feats: [bool; 6], bmp: bool, recon: bool,
    auth: usize,
    gw: Gw, gw_draft: Gw, gw_open: bool,
    status: String,
    hist: Vec<Hist>,
    freerdp: String,
    update_src: String,
    loglevel: String,
    monitor: Option<(u32, u32)>,
    upd: Arc<Mutex<Option<(String, String)>>>,
    upd_prompt: Option<(String, String)>,
    cur_file: Option<PathBuf>,
    confirm_save: Option<bool>,
    cred: Option<CredPrompt>,
    vault: Vec<(String, String, String)>, // saved RDP logons: host, user, password
    vault_saved: String,                  // what the Keychain item currently holds
    vault_locked: bool,                   // Keychain read failed: never overwrite the item
    sessions: Vec<Session>,
    last_log: PathBuf,
    upd_result: Arc<Mutex<Option<Result<PathBuf, String>>>>,
    upd_busy: bool,
    upd_manual: bool,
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
fn kc_del(svc: &str, acct: &str) { if let Ok(e) = keyring::Entry::new(svc, acct) { let _ = e.delete_credential(); } }
fn host_of(server: &str) -> String {
    let h = server.trim();
    if h.matches(':').count() == 1 { h.split(':').next().unwrap_or(h).to_string() } else { h.to_string() }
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

impl App {
    fn new() -> Self {
        let mut a = App {
            tab: Tab::General,
            server: String::new(), user: String::new(), pass: String::new(), save_cred: false,
            res: 8, multimon: false, color: 3, bar: true,
            audio: 0, keyb: 2, printers: true, clipboard: true, drives: false, smart: false,
            perf: 0, feats: PRESETS[0], bmp: true, recon: true,
            auth: 2,
            gw: Gw::default(), gw_draft: Gw::default(), gw_open: false,
            status: String::new(), hist: vec![], freerdp: String::new(), update_src: DEFAULT_UPDATE_SRC.into(),
            loglevel: String::new(), monitor: None, upd: Arc::new(Mutex::new(None)),
            upd_prompt: None, cur_file: None, confirm_save: None, cred: None,
            vault: vec![], vault_saved: String::new(), vault_locked: false,
            sessions: vec![], last_log: log_path(0),
            upd_result: Arc::new(Mutex::new(None)), upd_busy: false, upd_manual: false,
        };
        a.cfg_load();
        if !a.update_src.is_empty() && a.update_src != "off" {
            let (src, slot) = (a.update_src.clone(), a.upd.clone());
            std::thread::spawn(move || check_update(src, slot));
        }
        a
    }

    fn cfg_load(&mut self) {
        if let Ok(s) = std::fs::read_to_string(cfg_path()) {
            for l in s.lines() {
                let Some((k, v)) = l.split_once('=') else { continue };
                let f: Vec<&str> = v.split('|').collect();
                let g = |i: usize| f.get(i).unwrap_or(&"").to_string();
                match k {
                    "hist" => self.hist.push(Hist { server: g(0), user: g(1), gw: g(2) }),
                    "gw" => self.gw = Gw {
                        mode: g(0).parse().unwrap_or(0), host: g(1), logon: g(2).parse::<usize>().unwrap_or(0).min(2),
                        bypass: g(3) == "1", user: g(4), pass: String::new(), token: String::new(),
                    },
                    "freerdp" => self.freerdp = g(0),
                    "loglevel" => self.loglevel = g(0),
                    "update" => self.update_src = g(0),
                    _ => {}
                }
            }
        }
        self.vault_load();
    }

    // ---------- secrets: one Keychain item ----------
    fn vault_text(&self) -> String {
        let ok = |v: &str| !v.contains('\n') && !v.contains(SEP);
        let mut o = String::new();
        if (!self.gw.token.is_empty() || !self.gw.pass.is_empty()) && ok(&self.gw.token) && ok(&self.gw.pass) {
            o += &format!("gw{SEP}{}{SEP}{}\n", self.gw.token, self.gw.pass);
        }
        for (h, u, p) in &self.vault {
            if ok(h) && ok(u) && ok(p) { o += &format!("rdp{SEP}{h}{SEP}{u}{SEP}{p}\n"); }
        }
        o
    }
    fn vault_load(&mut self) {
        match kc_read(KC_SVC, KC_ACCT) {
            Err(()) => { self.vault_locked = true; self.status = "Keychain access denied: saved passwords not loaded".into(); }
            Ok(Some(t)) => {
                for l in t.lines() {
                    let f: Vec<&str> = l.split(SEP).collect();
                    match f.as_slice() {
                        ["gw", tok, pass] => { self.gw.token = tok.to_string(); self.gw.pass = pass.to_string(); }
                        ["rdp", h, u, p] => self.vault.push((h.to_string(), u.to_string(), p.to_string())),
                        _ => {}
                    }
                }
                self.vault_saved = self.vault_text();
            }
            Ok(None) => {
                // first run with the single item: pull in the old per-host items, then remove them
                let mut old: Vec<(&str, String)> = vec![];
                if let Ok(Some(v)) = kc_read(KC_GW_OLD, "token") { self.gw.token = v; old.push((KC_GW_OLD, "token".into())); }
                if let Ok(Some(v)) = kc_read(KC_GW_OLD, "password") { self.gw.pass = v; old.push((KC_GW_OLD, "password".into())); }
                let hosts: Vec<String> = self.hist.iter().map(|h| host_of(&h.server)).collect();
                for h in hosts {
                    if self.vault_find(&h).is_some() { continue; }
                    if let Ok(Some(v)) = kc_read(KC_RDP_OLD, &h) {
                        if let Some((u, p)) = v.split_once('\n') { self.vault.push((h.clone(), u.into(), p.into())); old.push((KC_RDP_OLD, h)); }
                    }
                }
                if !old.is_empty() && self.vault_save() { for (svc, acct) in old { kc_del(svc, &acct); } }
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
    fn vault_find(&self, host: &str) -> Option<(String, String)> {
        self.vault.iter().find(|e| e.0.eq_ignore_ascii_case(host)).map(|e| (e.1.clone(), e.2.clone()))
    }
    fn vault_put(&mut self, host: &str, user: &str, pass: &str) -> bool {
        self.vault.retain(|e| !e.0.eq_ignore_ascii_case(host));
        self.vault.push((host.into(), user.into(), pass.into()));
        self.vault_save()
    }

    fn cfg_save(&mut self) {
        let mut o = String::new();
        for h in &self.hist { o += &format!("hist={}|{}|{}\n", h.server, h.user, h.gw); }
        let g = &self.gw;
        o += &format!("gw={}|{}|{}|{}|{}\n", g.mode, g.host, g.logon, g.bypass as i32, g.user);
        if !self.freerdp.is_empty() { o += &format!("freerdp={}\n", self.freerdp); }
        if !self.loglevel.is_empty() { o += &format!("loglevel={}\n", self.loglevel); }
        o += &format!("update={}\n", self.update_src);
        let _ = std::fs::write(cfg_path(), o);
        self.vault_save(); // gateway token/password
    }

    fn find_freerdp(&self) -> Option<PathBuf> {
        if !self.freerdp.is_empty() { return Some(PathBuf::from(&self.freerdp)); }
        let names = ["sdl-freerdp3", "sdl3-freerdp3", "sdl-freerdp", "sdl3-freerdp", "xfreerdp3", "xfreerdp"];
        let mut dirs: Vec<PathBuf> = vec![];
        // 1) bundled copy: rusty-mstsc.app/Contents/Resources/freerdp/bin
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

    fn build_args(&self, server: &str, user: &str, pass: &str) -> Vec<String> {
        let mut a: Vec<String> = vec![format!("/v:{}", server)];
        if !user.is_empty() { a.push(format!("/u:{}", user)); }
        if !pass.is_empty() { a.push(format!("/p:{}", pass)); }
        if self.res >= 8 {
            // native full screen. FreeRDP connects at the screen's point size, then asks the server to switch to
            // the window's real pixel size and scale (200% on Retina). build-app.sh patches FreeRDP so that
            // request is actually sent in full screen. /size is ignored by FreeRDP when /f is set.
            a.push("/f".into());
            a.push("+dynamic-resolution".into());
        } else {
            let (w, h) = RES[self.res as usize];
            a.push(format!("/size:{}x{}", w, h));
            a.push("/smart-sizing".into());
        }
        if self.multimon { a.push("/multimon".into()); }
        a.push(format!("/bpp:{}", BPP[self.color.min(3)]));
        a.push(if self.clipboard { "/clipboard:direction-to:all".into() } else { "-clipboard".into() });
        if self.printers { a.push("/printer".into()); }
        if self.drives { a.push("+drives".into()); }
        if self.smart { a.push("/smartcard".into()); }
        a.push(format!("/audio-mode:{}", self.audio.min(2)));
        a.push(if self.keyb == 0 { "-grab-keyboard".into() } else { "+grab-keyboard".into() });
        if !self.loglevel.is_empty() { a.push(format!("/log-level:{}", self.loglevel)); }
        a.push(format!("/network:{}", NETNAME[self.perf.min(6)]));
        for i in 0..6 { a.push(format!("{}{}", if self.feats[i] { "+" } else { "-" }, FEAT_FLAG[i])); }
        a.push(format!("/cache:bitmap:{}", if self.bmp { "on" } else { "off" }));
        a.push(if self.recon { "+auto-reconnect".into() } else { "-auto-reconnect".into() });
        match self.auth { 0 => a.push("/cert:ignore".into()), 1 => a.push("/cert:deny".into()), _ => {} }
        if self.gw.mode == 1 {
            let g = &self.gw;
            let mut s = format!("/gateway:g:{},usage-method:{}", g.host.trim(), if g.bypass { "detect" } else { "direct" });
            match g.logon {
                1 => {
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

    fn connect(&mut self) {
        let server = self.server.trim().to_string();
        if server.is_empty() { self.status = "Enter computer name".into(); return; }
        if self.gw.mode == 1 {
            if self.gw.host.trim().is_empty() { self.status = "Advanced > Settings: enter RD Gateway server name".into(); return; }
            if self.gw.logon == 2 && self.gw.token.trim().is_empty() { self.status = "Advanced > Settings: enter Gateway Access Token".into(); return; }
            if self.gw.logon == 1 && (self.gw.pass.contains(',') || self.gw.user.contains(',')) { self.status = "Gateway user/password must not contain ','".into(); return; }
        }
        // saved credentials (like mstsc "Remember me")
        let (mut user, mut pass) = (self.user.clone(), self.pass.clone());
        let key = host_of(&server);
        if pass.is_empty() {
            if let Some((u, p)) = self.vault_find(&key) { if user.is_empty() || user == u { user = u; pass = p; } }
        }
        // no usable credentials: ask in our own dialog, not FreeRDP's native login window
        let need_gw = self.gw.mode == 1 && self.gw.logon == 1 && (self.gw.user.is_empty() || self.gw.pass.is_empty());
        if user.is_empty() || pass.is_empty() || need_gw {
            self.cred = Some(CredPrompt { user, pass, gw_user: self.gw.user.clone(), gw_pass: self.gw.pass.clone(), need_gw });
            self.status = "Enter credentials to connect".into();
            return;
        }
        if self.save_cred && !user.is_empty() && !pass.is_empty() && !self.vault_put(&key, &user, &pass) {
            self.status = "Could not save credentials".into();
        }
        if self.sessions.iter().any(|s| s.server.eq_ignore_ascii_case(&server) && s.user.eq_ignore_ascii_case(&user)) {
            self.status = format!("Session to {} already running", server); return;
        }
        let Some(bin) = self.find_freerdp() else { self.status = "Bundled FreeRDP missing. Build with ./build-app.sh (or brew install freerdp)".into(); return };
        let args = self.build_args(&server, &user, &pass);
        if args.iter().any(|a| a.contains('\n')) { self.status = "Invalid character (newline) in a field".into(); return; }
        let log = (0..).map(log_path).find(|p| self.sessions.iter().all(|s| &s.log != p)).unwrap();
        let (so, se) = match std::fs::File::create(&log).and_then(|f| f.try_clone().map(|g| (f, g))) {
            Ok((a, b)) => (Stdio::from(a), Stdio::from(b)),
            Err(_) => (Stdio::null(), Stdio::null()),
        };
        let mut cmd = Command::new(&bin);
        if std::env::var_os("SSL_CERT_FILE").is_none() {
            cmd.env("SSL_CERT_FILE", "/etc/ssl/cert.pem");
        }
        cmd.env("SDL_MAC_BACKGROUND_APP", "1");
        let mut child = match cmd.arg("/args-from:stdin")
        .stdin(Stdio::piped()).stdout(so).stderr(se).spawn() {
            Ok(c) => c,
            Err(e) => { self.status = format!("Cannot start {}: {}", bin.display(), e); return; }
        };
        if let Some(mut si) = child.stdin.take() { let _ = si.write_all((args.join("\n") + "\n").as_bytes()); }
        for s in &mut self.sessions { s.front_until = None; } // only newest takes focus
        self.last_log = log.clone();
        self.sessions.push(Session { child, server: server.clone(), user: user.clone(), log,
            front_until: Some(Instant::now() + Duration::from_secs(10)) });
        self.status = "Session started".into();
        self.hist.retain(|h| !h.server.eq_ignore_ascii_case(&server));
        self.hist.insert(0, Hist { server, user: self.user.clone(), gw: if self.gw.mode == 1 { self.gw.host.trim().into() } else { String::new() } });
        self.hist.truncate(15);
        self.cfg_save();
    }

    fn pick_host(&mut self, i: usize) {
        let Some(h) = self.hist.get(i).cloned() else { return };
        self.server = h.server.clone();
        self.user = h.user;
        self.pass.clear(); self.save_cred = false;
        if !h.gw.is_empty() { self.gw.mode = 1; self.gw.host = h.gw; }
        if let Some((u, p)) = self.vault_find(&host_of(&h.server)) {
            if self.user.is_empty() || self.user == u { self.user = u; self.pass = p; self.save_cred = true; }
        }
    }

    // ---------- .rdp ----------
    fn rdp_text(&self) -> String {
        let g = &self.gw;
        let (w, h) = if self.res >= 8 { (1920, 1080) } else { RES[self.res as usize] };
        let mut o = String::new();
        o += &format!("full address:s:{}\nusername:s:{}\n", self.server, self.user);
        o += &format!("screen mode id:i:{}\ndesktopwidth:i:{}\ndesktopheight:i:{}\n", if self.res >= 8 { 2 } else { 1 }, w, h);
        o += &format!("session bpp:i:{}\nuse multimon:i:{}\ndisplayconnectionbar:i:{}\n", BPP[self.color.min(3)], self.multimon as i32, self.bar as i32);
        o += &format!("audiomode:i:{}\nkeyboardhook:i:{}\n", self.audio, self.keyb);
        o += &format!("redirectprinters:i:{}\nredirectclipboard:i:{}\nredirectsmartcards:i:{}\ndrivestoredirect:s:{}\n",
            self.printers as i32, self.clipboard as i32, self.smart as i32, if self.drives { "*" } else { "" });
        o += &format!("bitmapcachepersistenable:i:{}\nautoreconnection enabled:i:{}\n", self.bmp as i32, self.recon as i32);
        o += &format!("authentication level:i:{}\nenablecredsspsupport:i:1\nprompt for credentials:i:1\n", self.auth);
        let usage = if g.mode == 1 { if g.bypass { 2 } else { 1 } } else { 4 };
        o += &format!("gatewayhostname:s:{}\ngatewayusagemethod:i:{}\ngatewayprofileusagemethod:i:{}\ngatewaycredentialssource:i:{}\n",
            if g.mode == 1 { g.host.trim() } else { "" }, usage, (g.mode == 1) as i32, CREDSRC[g.logon.min(2)]);
        // gatewayaccesstoken is intentionally never written to a file
        o
    }
    fn do_save(&mut self, as_new: bool) {
        let path = match (as_new, self.cur_file.clone()) {
            (false, Some(p)) => p,
            _ => match rfd::FileDialog::new().add_filter("RDP files", &["rdp"]).save_file() { Some(p) => p, None => return },
        };
        self.status = if std::fs::write(&path, self.rdp_text()).is_ok() { self.cur_file = Some(path); "Saved".into() } else { "Save failed".into() };
    }
    fn request_save(&mut self, as_new: bool) {
        if self.gw.mode == 1 && self.gw.logon == 2 { self.confirm_save = Some(as_new); } else { self.do_save(as_new); }
    }
    fn rdp_load(&mut self) {
        let Some(p) = rfd::FileDialog::new().add_filter("RDP files", &["rdp"]).pick_file() else { return };
        let Ok(b) = std::fs::read(&p) else { self.status = "Cannot read file".into(); return };
        let t = if b.starts_with(&[0xFF, 0xFE]) {
            let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            String::from_utf16_lossy(&u)
        } else { String::from_utf8_lossy(&b).into_owned() };
        let (mut dw, mut dh, mut full) = (0u32, 0u32, false);
        let (mut gh, mut gum, mut gcs, mut tok) = (String::new(), -1i32, -1i32, String::new());
        for l in t.lines() {
            let mut it = l.trim().splitn(3, ':');
            let (Some(k), Some(_), Some(v)) = (it.next(), it.next(), it.next()) else { continue };
            let n = v.trim().parse::<i32>().unwrap_or(0);
            match k.trim().to_lowercase().as_str() {
                "full address" => self.server = v.into(),
                "username" => self.user = v.into(),
                "gatewayhostname" => gh = v.trim().into(),
                "gatewayusagemethod" => gum = n,
                "gatewaycredentialssource" => gcs = n,
                "gatewayaccesstoken" => tok = v.trim().into(),
                "redirectclipboard" => self.clipboard = n == 1,
                "redirectprinters" => self.printers = n == 1,
                "redirectsmartcards" => self.smart = n == 1,
                "drivestoredirect" => self.drives = !v.is_empty(),
                "screen mode id" => full = n == 2,
                "desktopwidth" => dw = n as u32,
                "desktopheight" => dh = n as u32,
                "session bpp" => if let Some(i) = BPP.iter().position(|b| *b as i32 == n) { self.color = i },
                "use multimon" => self.multimon = n == 1,
                "audiomode" => self.audio = n.clamp(0, 2) as usize,
                "keyboardhook" => self.keyb = n.clamp(0, 2) as usize,
                "authentication level" => self.auth = n.clamp(0, 2) as usize,
                "bitmapcachepersistenable" => self.bmp = n == 1,
                "autoreconnection enabled" => self.recon = n == 1,
                "displayconnectionbar" => self.bar = n == 1,
                _ => {}
            }
        }
        self.res = if full { 8 } else { RES.iter().position(|r| r.0 == dw && r.1 == dh).unwrap_or(2) as u32 };
        let use_gw = !gh.is_empty() && gum != 0 && gum != 4;
        self.gw.mode = use_gw as u8;
        if use_gw {
            self.gw.host = gh; self.gw.bypass = gum == 2;
            self.gw.logon = if !tok.is_empty() || gcs == 5 { 2 } else if gcs == 0 { 1 } else { 0 };
            if !tok.is_empty() { self.gw.token = tok; }
        }
        self.cur_file = Some(p);
        self.status = "Loaded".into();
    }

    // ---------- tabs ----------
    fn tab_general(&mut self, ui: &mut egui::Ui) {
        let mut pick = None;
        ui.group(|ui| {
            ui.label(RichText::new("Logon settings").strong());
            ui.label("Enter the name of the remote computer.");
            ui.horizontal(|ui| {
                ui.label("Computer:");
                ui.add(egui::TextEdit::singleline(&mut self.server).desired_width(250.0));
                egui::ComboBox::from_id_salt("hist").selected_text("▼").width(24.0).show_ui(ui, |ui| {
                    for i in 0..self.hist.len() {
                        if ui.selectable_label(false, self.hist[i].server.clone()).clicked() { pick = Some(i); }
                    }
                });
            });
            ui.horizontal(|ui| { ui.label("User name:"); ui.add(egui::TextEdit::singleline(&mut self.user).desired_width(250.0)); });
            ui.horizontal(|ui| { ui.label("Password:"); ui.add(egui::TextEdit::singleline(&mut self.pass).password(true).desired_width(250.0)); });
            ui.checkbox(&mut self.save_cred, "Allow me to save credentials");
        });
        if let Some(i) = pick { self.pick_host(i); }
        ui.group(|ui| {
            ui.label(RichText::new("Connection settings").strong());
            ui.label("Save the current connection settings to an RDP file or open a saved connection.");
            ui.horizontal(|ui| {
                if ui.button("Save").clicked() { self.request_save(false); }
                if ui.button("Save As...").clicked() { self.request_save(true); }
                if ui.button("Open...").clicked() { self.rdp_load(); }
            });
        });
    }
    fn tab_display(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.label(RichText::new("Display configuration").strong());
            ui.label("Choose the size of your remote desktop. Drag the slider all the way to the right to use the full screen.");
            ui.horizontal(|ui| {
                ui.label("Small");
                ui.add(egui::Slider::new(&mut self.res, 0..=8).show_value(false));
                ui.label("Large");
            });
            ui.label(if self.res >= 8 { "Full Screen".to_string() } else { format!("{} by {} pixels", RES[self.res as usize].0, RES[self.res as usize].1) });
            ui.checkbox(&mut self.multimon, "Use all my monitors for the remote session");
        });
        ui.group(|ui| {
            ui.label(RichText::new("Colors").strong());
            ui.label("Choose the color depth of the remote session.");
            egui::ComboBox::from_id_salt("color").selected_text(COLORS[self.color.min(3)]).show_ui(ui, |ui| {
                for (i, c) in COLORS.iter().enumerate() { ui.selectable_value(&mut self.color, i, *c); }
            });
        });
        ui.checkbox(&mut self.bar, "Display the connection bar when I use the full screen");
    }
    fn tab_local(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.label(RichText::new("Remote audio").strong());
            egui::ComboBox::from_id_salt("audio").selected_text(AUDIO[self.audio.min(2)]).show_ui(ui, |ui| {
                for (i, c) in AUDIO.iter().enumerate() { ui.selectable_value(&mut self.audio, i, *c); }
            });
        });
        ui.group(|ui| {
            ui.label(RichText::new("Keyboard").strong());
            ui.label("Apply Windows key combinations:");
            egui::ComboBox::from_id_salt("keyb").selected_text(KEYB[self.keyb.min(2)]).show_ui(ui, |ui| {
                for (i, c) in KEYB.iter().enumerate() { ui.selectable_value(&mut self.keyb, i, *c); }
            });
        });
        ui.group(|ui| {
            ui.label(RichText::new("Local devices and resources").strong());
            ui.label("Choose the devices and resources that you want to use in your remote session.");
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.printers, "Printers");
                ui.checkbox(&mut self.clipboard, "Clipboard");
                ui.checkbox(&mut self.drives, "Drives");
                ui.checkbox(&mut self.smart, "Smart cards");
            });
        });
    }
    fn tab_experience(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.label(RichText::new("Performance").strong());
            ui.label("Choose your connection speed to optimize performance.");
            let old = self.perf;
            egui::ComboBox::from_id_salt("perf").selected_text(PERF[self.perf.min(6)]).show_ui(ui, |ui| {
                for (i, c) in PERF.iter().enumerate() { ui.selectable_value(&mut self.perf, i, *c); }
            });
            if self.perf != old { self.feats = PRESETS[self.perf.min(6)]; }
            for i in 0..6 { ui.checkbox(&mut self.feats[i], FEATS[i]); }
        });
        ui.checkbox(&mut self.bmp, "Persistent bitmap caching");
        ui.checkbox(&mut self.recon, "Reconnect if the connection is dropped");
    }
    fn tab_advanced(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.label(RichText::new("Server authentication").strong());
            ui.label("If server authentication fails:");
            egui::ComboBox::from_id_salt("auth").selected_text(AUTH[self.auth.min(2)]).show_ui(ui, |ui| {
                for (i, c) in AUTH.iter().enumerate() { ui.selectable_value(&mut self.auth, i, *c); }
            });
        });
        ui.group(|ui| {
            ui.label(RichText::new("Connect from anywhere").strong());
            ui.label("Configure settings to connect through Remote Desktop Gateway when I am working remotely.");
            if ui.button("Settings...").clicked() { self.gw_draft = self.gw.clone(); self.gw_open = true; }
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // monitor_size is in egui points; FreeRDP /size needs physical pixels (x2 on Retina)
        if let Some(m) = ctx.input(|i| i.viewport().monitor_size) {
            let ppp = ctx.pixels_per_point();
            self.monitor = Some(((m.x * ppp).round() as u32, (m.y * ppp).round() as u32));
        }
        let mut i = 0;
        while i < self.sessions.len() {
            let s = &mut self.sessions[i];
            if let Ok(Some(st)) = s.child.try_wait() {
                let e = tail_errors(&s.log);
                self.status = if st.success() && e.is_empty() { format!("{}: session ended", s.server) }
                    else { format!("{}: session ended ({})\n{}", s.server, st, e) };
                self.last_log = s.log.clone();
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
            if !self.status.is_empty() { ui.add(egui::Label::new(self.status.clone()).wrap()); }
            ui.horizontal(|ui| {
                if self.last_log.exists() && ui.button("Open log").clicked() { let _ = Command::new("open").arg(&self.last_log).spawn(); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add_sized([90.0, 26.0], egui::Button::new("Connect")).clicked() { self.connect(); }
                });
            });
            ui.horizontal(|ui| { ui.label(format!("rusty-mstsc v{}", VERSION)); ui.hyperlink_to("GitHub", GITHUB_URL); });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.label(RichText::new("Remote Desktop").size(14.0).color(Color32::from_rgb(0, 51, 153)));
            ui.label(RichText::new("rusty-mstsc").size(26.0).strong().color(Color32::from_rgb(0, 51, 153)));
            ui.separator();
            ui.horizontal(|ui| {
                for (t, n) in [(Tab::General, "General"), (Tab::Display, "Display"), (Tab::Local, "Local Resources"),
                               (Tab::Experience, "Experience"), (Tab::Advanced, "Advanced")] {
                    ui.selectable_value(&mut self.tab, t, n);
                }
            });
            ui.separator();
            match self.tab {
                Tab::General => self.tab_general(ui),
                Tab::Display => self.tab_display(ui),
                Tab::Local => self.tab_local(ui),
                Tab::Experience => self.tab_experience(ui),
                Tab::Advanced => self.tab_advanced(ui),
            }
        });

        // RD Gateway Server Settings
        if self.gw_open {
            let (mut open, mut ok, mut cancel) = (true, false, false);
            egui::Window::new("RD Gateway Server Settings").open(&mut open).collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.radio_value(&mut self.gw_draft.mode, 0, "Do not use an RD Gateway server");
                ui.radio_value(&mut self.gw_draft.mode, 1, "Use these RD Gateway server settings:");
                ui.add_enabled_ui(self.gw_draft.mode == 1, |ui| {
                    egui::Grid::new("gwgrid").num_columns(2).show(ui, |ui| {
                        ui.label("Server name:");
                        ui.add(egui::TextEdit::singleline(&mut self.gw_draft.host).desired_width(260.0));
                        ui.end_row();
                        ui.label("Logon method:");
                        egui::ComboBox::from_id_salt("logon").selected_text(LOGON[self.gw_draft.logon.min(2)]).show_ui(ui, |ui| {
                            for (i, c) in LOGON.iter().enumerate() { ui.selectable_value(&mut self.gw_draft.logon, i, *c); }
                        });
                        ui.end_row();
                        if self.gw_draft.logon == 1 {
                            ui.label("Gateway user:");
                            ui.add(egui::TextEdit::singleline(&mut self.gw_draft.user).desired_width(260.0));
                            ui.end_row();
                            ui.label("Gateway password:");
                            ui.add(egui::TextEdit::singleline(&mut self.gw_draft.pass).password(true).desired_width(260.0));
                            ui.end_row();
                        }
                        if self.gw_draft.logon == 2 {
                            ui.label("Access token:");
                            ui.add(egui::TextEdit::singleline(&mut self.gw_draft.token).password(true).desired_width(260.0));
                            ui.end_row();
                        }
                    });
                    ui.checkbox(&mut self.gw_draft.bypass, "Bypass RD Gateway server for local addresses");
                });
                ui.label(RichText::new("Token and passwords are kept in the macOS Keychain.").small());
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() { ok = true; }
                    if ui.button("Cancel").clicked() { cancel = true; }
                });
            });
            if ok { self.gw = self.gw_draft.clone(); self.cfg_save(); }
            if ok || cancel || !open { self.gw_open = false; }
        }

        // token-not-saved notice
        if let Some(as_new) = self.confirm_save {
            let (mut ok, mut cancel) = (false, false);
            egui::Window::new("rusty-mstsc").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.label("The Gateway Access Token will not be saved to the .rdp file.");
                ui.label("You must enter it again each time you connect.");
                ui.horizontal(|ui| { if ui.button("OK").clicked() { ok = true; } if ui.button("Cancel").clicked() { cancel = true; } });
            });
            if ok { self.confirm_save = None; self.do_save(as_new); }
            if cancel { self.confirm_save = None; }
        }

        // credential prompt: replaces FreeRDP's native login window (see connect())
        if let Some(mut c) = self.cred.take() {
            let (mut open, mut ok, mut cancel) = (true, false, false);
            egui::Window::new("rusty-mstsc").open(&mut open).collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                ui.label(RichText::new("Enter your credentials").size(14.0).strong().color(Color32::from_rgb(0, 51, 153)));
                ui.label(format!("Remote computer: {}", self.server.trim()));
                egui::Grid::new("credgrid").num_columns(2).show(ui, |ui| {
                    ui.label("User name:");
                    ui.add(egui::TextEdit::singleline(&mut c.user).desired_width(260.0));
                    ui.end_row();
                    ui.label("Password:");
                    ui.add(egui::TextEdit::singleline(&mut c.pass).password(true).desired_width(260.0));
                    ui.end_row();
                    if c.need_gw {
                        ui.label("Gateway user:");
                        ui.add(egui::TextEdit::singleline(&mut c.gw_user).desired_width(260.0));
                        ui.end_row();
                        ui.label("Gateway password:");
                        ui.add(egui::TextEdit::singleline(&mut c.gw_pass).password(true).desired_width(260.0));
                        ui.end_row();
                    }
                });
                let gw_ok = !c.need_gw || (!c.gw_user.is_empty() && !c.gw_pass.is_empty() && !c.gw_user.contains(',') && !c.gw_pass.contains(','));
                let valid = !c.user.trim().is_empty() && !c.pass.is_empty() && gw_ok;
                ui.horizontal(|ui| {
                    if ui.add_enabled(valid, egui::Button::new("Connect")).clicked() { ok = true; }
                    if ui.button("Cancel").clicked() { cancel = true; }
                });
            });
            if ok {
                self.user = c.user.clone();
                self.pass = c.pass.clone();
                if c.need_gw { self.gw.user = c.gw_user.clone(); self.gw.pass = c.gw_pass.clone(); }
                self.connect();
            } else if cancel || !open {
                self.status = "Connection cancelled".into();
            } else {
                self.cred = Some(c);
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
        viewport: egui::ViewportBuilder::default().with_inner_size([440.0, 600.0]).with_resizable(false).with_title("rusty-mstsc"),
        ..Default::default()
    };
    eframe::run_native("rusty-mstsc", opts, Box::new(|_cc| Ok(Box::new(App::new()))))
}