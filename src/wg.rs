//! WireGuard operations: reading .conf files and live status, and enabling/disabling tunnels.

use std::{
    collections::HashMap,
    fs, io,
    path::PathBuf,
    process::Command,
    sync::mpsc::Sender,
    thread,
    time::Instant,
};

#[cfg(unix)]
use std::{os::unix::process::CommandExt, path::Path};
#[cfg(windows)]
use std::{os::windows::process::CommandExt, time::Duration};

/// Windows: do not flash a console window for child processes.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Directory with the `.conf` files of the tunnels (Linux: `/etc/wireguard`).
///
/// Windows has no such folder: the tunnels are read from the WireGuard app itself.
#[cfg(unix)]
pub fn wg_dir() -> PathBuf {
    PathBuf::from("/etc/wireguard")
}

/// Where the tunnels come from, for messages.
pub fn source_description() -> String {
    #[cfg(windows)]
    {
        "the WireGuard app".to_string()
    }
    #[cfg(not(windows))]
    {
        wg_dir().display().to_string()
    }
}

/// Directory with wgctui's own files (settings, favorites).
///
/// Linux: `/etc`. Windows: `%ProgramData%\wgctui`.
pub fn data_dir() -> PathBuf {
    #[cfg(windows)]
    {
        let base = std::env::var_os("ProgramData")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"));
        base.join("wgctui")
    }
    #[cfg(not(windows))]
    {
        PathBuf::from("/etc")
    }
}

/// Settings file: `/etc/wgctui.conf` on Linux, `%ProgramData%\wgctui\wgctui.conf` on Windows.
pub fn config_path() -> PathBuf {
    data_dir().join("wgctui.conf")
}

/// Favorites file: `/etc/wgctui-favorites.conf` on Linux,
/// `%ProgramData%\wgctui\wgctui-favorites.conf` on Windows.
pub fn favorites_path() -> PathBuf {
    data_dir().join("wgctui-favorites.conf")
}

/// Star-count cache: `/var/cache/wgctui/stars.txt` on Linux, `%ProgramData%\wgctui\cache\stars.txt`
/// on Windows.
pub fn stars_cache_path() -> PathBuf {
    #[cfg(windows)]
    {
        data_dir().join("cache").join("stars.txt")
    }
    #[cfg(not(windows))]
    {
        PathBuf::from("/var/cache/wgctui/stars.txt")
    }
}

/// Create wgctui's own directory (settings, favorites, cache). On Windows it is restricted to
/// Administrators and SYSTEM, because the cache holds data read from the tunnel configurations
/// (`%ProgramData%` is readable by every user). No tunnel folder is created: the tunnels are read
/// from the WireGuard app.
pub fn ensure_dirs() {
    #[cfg(windows)]
    {
        let root = data_dir();
        let existed = root.exists();
        let _ = fs::create_dir_all(&root);
        if !existed {
            let _ = Command::new("icacls")
                .arg(&root)
                .args([
                    "/inheritance:r",
                    "/grant:r",
                    "*S-1-5-32-544:(OI)(CI)F", // Administrators
                    "/grant:r",
                    "*S-1-5-18:(OI)(CI)F", // SYSTEM
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
    }
}

#[derive(Clone, Default)]
pub struct Peer {
    pub public_key: String,
    pub endpoint: String,
    pub allowed_ips: String,
    pub handshake: u64,
    pub rx: u64,
    pub tx: u64,
    pub keepalive: String,
}

#[derive(Clone, Default)]
struct Iface {
    public_key: String,
    listen_port: String,
    peers: Vec<Peer>,
}

pub struct Tunnel {
    pub name: String,
    pub active: bool,
    /// Some(true) = enabling, Some(false) = disabling.
    pub busy: Option<bool>,
    /// .conf contents with keys hidden.
    pub conf: String,
    pub address: String,
    pub endpoint: String,
    /// Only available when the tunnel is active.
    pub public_key: String,
    pub listen_port: String,
    pub peers: Vec<Peer>,
}

impl Tunnel {
    pub fn rx(&self) -> u64 {
        self.peers.iter().map(|p| p.rx).sum()
    }
    pub fn tx(&self) -> u64 {
        self.peers.iter().map(|p| p.tx).sum()
    }
    pub fn last_handshake(&self) -> u64 {
        self.peers.iter().map(|p| p.handshake).max().unwrap_or(0)
    }
}

/// Tunnel state when read, used to calculate speeds.
pub struct Snapshot {
    pub tunnels: Vec<Tunnel>,
    pub at: Instant,
}

/// Messages sent to the interface by worker threads.
pub enum Msg {
    /// A `wg-quick up/down` command finished.
    Toggled {
        name: String,
        up: bool,
        result: Result<(), String>,
    },
    /// A snapshot requested by `spawn_refresh` arrived (the ID discards stale responses).
    Snapshot(u64, io::Result<Snapshot>),
}

/// A tunnel is active if its network interface exists (`wg-quick` uses the .conf file name).
#[cfg(unix)]
pub fn is_active(name: &str) -> bool {
    Path::new("/sys/class/net").join(name).exists()
}

/// A tunnel is active if its WireGuard service (`WireGuardTunnel$<name>`) is running or starting.
#[cfg(windows)]
pub fn is_active(name: &str) -> bool {
    matches!(service_state(name), Some(ServiceState::Running | ServiceState::Starting))
}

#[cfg(windows)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum ServiceState {
    Running,
    Starting,
    Other,
}

/// State of the tunnel's Windows service; `None` if the service does not exist.
#[cfg(windows)]
fn service_state(name: &str) -> Option<ServiceState> {
    let out = Command::new("sc.exe")
        .args(["query", &format!("WireGuardTunnel${name}")])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Some(if text.contains("RUNNING") {
        ServiceState::Running
    } else if text.contains("START_PENDING") {
        ServiceState::Starting
    } else {
        ServiceState::Other
    })
}

/// Full path of a WireGuard for Windows tool (`wireguard.exe`, `wg.exe`): the default install
/// directory if it is there, otherwise whatever is on the PATH.
#[cfg(windows)]
fn wg_tool(exe: &str) -> PathBuf {
    for var in ["ProgramFiles", "ProgramW6432"] {
        if let Some(base) = std::env::var_os(var) {
            let p = PathBuf::from(base).join("WireGuard").join(exe);
            if p.exists() {
                return p;
            }
        }
    }
    PathBuf::from(exe)
}

/// Hide private and preshared keys in the text of a .conf file.
pub fn redact(txt: &str) -> String {
    txt.lines()
        .map(|l| {
            let low = l.trim().to_lowercase();
            if low.starts_with("privatekey") {
                "PrivateKey = (hidden)".to_string()
            } else if low.starts_with("presharedkey") {
                "PresharedKey = (hidden)".to_string()
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Read the .conf file, hiding private and preshared keys.
#[cfg(unix)]
fn read_redacted(path: &Path) -> String {
    match fs::read_to_string(path) {
        Ok(txt) => redact(&txt),
        Err(e) => format!("Could not read {}: {e}", path.display()),
    }
}

/// Extract the first Address and Endpoint from the .conf file.
fn parse_conf_summary(conf: &str) -> (String, String) {
    let (mut address, mut endpoint) = (String::new(), String::new());
    for line in conf.lines() {
        let t = line.trim();
        if t.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            match k.trim().to_lowercase().as_str() {
                "address" if address.is_empty() => address = v.trim().to_string(),
                "endpoint" if endpoint.is_empty() => endpoint = v.trim().to_string(),
                _ => {}
            }
        }
    }
    (address, endpoint)
}

/// `wg show all dump`: one line per interface (5 fields) and one per peer (9 fields),
/// separated by tabs.
fn read_wg_dump() -> HashMap<String, Iface> {
    let mut map: HashMap<String, Iface> = HashMap::new();
    let mut cmd = wg_command();
    let Ok(out) = cmd.args(["show", "all", "dump"]).output() else {
        return map;
    };
    if !out.status.success() {
        return map;
    }
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() >= 9 {
            map.entry(f[0].to_string()).or_default().peers.push(Peer {
                public_key: f[1].into(),
                endpoint: f[3].into(),
                allowed_ips: f[4].into(),
                handshake: f[5].parse().unwrap_or(0),
                rx: f[6].parse().unwrap_or(0),
                tx: f[7].parse().unwrap_or(0),
                keepalive: f[8].into(),
            });
        } else if f.len() == 5 {
            let iface = map.entry(f[0].to_string()).or_default();
            iface.public_key = f[2].into();
            iface.listen_port = f[3].into();
        }
    }
    map
}

/// The `wg` command (on Windows, `wg.exe` from the WireGuard install directory).
fn wg_command() -> Command {
    #[cfg(windows)]
    {
        let mut c = Command::new(wg_tool("wg.exe"));
        c.creation_flags(CREATE_NO_WINDOW);
        c
    }
    #[cfg(not(windows))]
    {
        Command::new("wg")
    }
}

/// Where a tunnel's configuration comes from.
struct Source {
    name: String,
    /// Linux: the `.conf` file. Windows: the `.conf.dpapi` file kept (encrypted) by WireGuard for
    /// Windows itself.
    path: PathBuf,
}

/// Folder where WireGuard for Windows keeps the tunnels created in its own app, as
/// `<n>.conf.dpapi`. They are encrypted for the SYSTEM account, so an Administrator cannot read
/// them (`crate::sysdump` does it through a short-lived SYSTEM task), but the tunnel service can
/// load them: `wireguard.exe /installtunnelservice` accepts them as they are.
#[cfg(windows)]
pub fn official_dir() -> PathBuf {
    for var in ["ProgramFiles", "ProgramW6432"] {
        if let Some(base) = std::env::var_os(var) {
            let dir = PathBuf::from(base).join("WireGuard").join("Data").join("Configurations");
            if dir.exists() {
                return dir;
            }
        }
    }
    PathBuf::from(r"C:\Program Files\WireGuard\Data\Configurations")
}

/// What the details panel shows for a tunnel whose configuration could not be decrypted (yet).
#[cfg(windows)]
const ENCRYPTED_NOTE: &str = "(Reading the configuration from the WireGuard app...\n\
If this stays, it is encrypted by Windows and can only be shown while the tunnel is active.)";

#[cfg(unix)]
fn list_sources() -> io::Result<Vec<Source>> {
    Ok(fs::read_dir(wg_dir())?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("conf"))
        .filter_map(|p| {
            let name = p.file_stem()?.to_str()?.to_string();
            Some(Source { name, path: p })
        })
        .collect())
}

/// Windows: the tunnels of the WireGuard app (`<n>.conf.dpapi`).
#[cfg(windows)]
fn list_sources() -> io::Result<Vec<Source>> {
    let dir = official_dir();
    let entries = fs::read_dir(&dir).map_err(|e| {
        io::Error::new(
            e.kind(),
            format!("{} ({e}); is WireGuard for Windows installed?", dir.display()),
        )
    })?;
    Ok(entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter_map(|p| {
            let name = p.file_name()?.to_str()?.strip_suffix(".conf.dpapi")?.to_string();
            Some(Source { name, path: p })
        })
        .collect())
}

/// File to hand to the tunnel service: the encrypted file of the WireGuard app.
#[cfg(windows)]
fn config_for_service(name: &str) -> Option<PathBuf> {
    let official = official_dir().join(format!("{name}.conf.dpapi"));
    official.exists().then_some(official)
}

/// Text for an empty list.
pub fn no_tunnels_message() -> String {
    #[cfg(windows)]
    {
        "No tunnels found. Create or import them in the WireGuard app.".to_string()
    }
    #[cfg(not(windows))]
    {
        format!("No .conf files found in {}", wg_dir().display())
    }
}

/// Windows: the key of the tunnel files (name and modification time), to notice when the WireGuard
/// app adds, changes or deletes a tunnel and the configurations must be read again.
#[cfg(windows)]
fn sources_signature(sources: &[Source]) -> String {
    let mut v: Vec<String> = sources
        .iter()
        .map(|s| {
            let m = fs::metadata(&s.path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());
            format!("{}={m}", s.name)
        })
        .collect();
    v.sort();
    v.join(";")
}

/// Windows: configurations of the tunnels (keys hidden) as read by the SYSTEM helper.
#[cfg(windows)]
#[derive(Default)]
struct ConfCache {
    /// Signature of the files the `confs` were read from.
    signature: String,
    /// Signature of the last attempt that failed (not repeated until the files change).
    failed: String,
    running: bool,
    confs: HashMap<String, String>,
}

#[cfg(windows)]
static CONF_CACHE: std::sync::Mutex<Option<ConfCache>> = std::sync::Mutex::new(None);

/// Windows: configurations to show now, and a background read if the files changed. The read takes
/// a second or two, so the list is shown at once and the details fill in on a later refresh.
#[cfg(windows)]
fn cached_confs(sources: &[Source]) -> HashMap<String, String> {
    let sig = sources_signature(sources);
    let mut guard = CONF_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let cache = guard.get_or_insert_with(ConfCache::default);
    if !cache.running && cache.signature != sig && cache.failed != sig {
        cache.running = true;
        let sig = sig.clone();
        thread::spawn(move || {
            let result = crate::sysdump::fetch();
            let mut guard = CONF_CACHE.lock().unwrap_or_else(|e| e.into_inner());
            let cache = guard.get_or_insert_with(ConfCache::default);
            cache.running = false;
            match result {
                Ok(confs) => {
                    cache.confs = confs;
                    cache.signature = sig;
                }
                Err(_) => cache.failed = sig,
            }
        });
    }
    cache.confs.clone()
}

pub fn load_tunnels() -> io::Result<Vec<Tunnel>> {
    let dump = read_wg_dump();
    let sources = list_sources()?;
    #[cfg(windows)]
    let confs = cached_confs(&sources);
    let mut list: Vec<Tunnel> = sources
        .into_iter()
        .map(|src| {
            let Source { name, path } = src;
            #[cfg(windows)]
            let conf = {
                let _ = &path;
                confs.get(&name).cloned().unwrap_or_else(|| ENCRYPTED_NOTE.to_string())
            };
            #[cfg(not(windows))]
            let conf = read_redacted(&path);
            let (address, mut endpoint) = parse_conf_summary(&conf);
            // Windows: the dump only lists interfaces that are up, so there is no need to run
            // `sc query` once per tunnel on every refresh.
            #[cfg(windows)]
            let active = dump.contains_key(&name);
            #[cfg(not(windows))]
            let active = is_active(&name);
            let (public_key, listen_port, peers) = match dump.get(&name) {
                Some(i) if active => (i.public_key.clone(), i.listen_port.clone(), i.peers.clone()),
                _ => Default::default(),
            };
            // Without a readable .conf, the live peer tells us where the tunnel connects.
            if endpoint.is_empty() {
                if let Some(p) = peers.iter().find(|p| !p.endpoint.is_empty() && p.endpoint != "(none)") {
                    endpoint = p.endpoint.clone();
                }
            }
            Tunnel {
                name,
                active,
                busy: None,
                conf,
                address,
                endpoint,
                public_key,
                listen_port,
                peers,
            }
        })
        .collect();
    list.sort_by_key(|a| a.name.to_lowercase());
    Ok(list)
}

fn last_lines(s: &str, n: usize) -> String {
    let lines: Vec<&str> = s.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let start = lines.len().saturating_sub(n);
    lines[start..].join(" | ")
}

/// Run `wg-quick up|down` (Windows: install/uninstall the tunnel service) on its own thread so
/// multiple operations can be requested at once without blocking the interface.
pub fn spawn_toggle(name: String, up: bool, tx: Sender<Msg>) {
    thread::spawn(move || {
        let result = toggle(&name, up);
        let _ = tx.send(Msg::Toggled { name, up, result });
    });
}

#[cfg(unix)]
fn toggle(name: &str, up: bool) -> Result<(), String> {
    let action = if up { "up" } else { "down" };
    match Command::new("wg-quick").args([action, name]).output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(last_lines(&String::from_utf8_lossy(&o.stderr), 2)),
        Err(e) => Err(format!("Could not run wg-quick: {e}")),
    }
}

/// Windows equivalent of `wg-quick up|down`: `wireguard.exe /installtunnelservice <conf>` creates
/// and starts the `WireGuardTunnel$<name>` service; `/uninstalltunnelservice <name>` removes it.
#[cfg(windows)]
fn toggle(name: &str, up: bool) -> Result<(), String> {
    let exe = wg_tool("wireguard.exe");
    let mut cmd = Command::new(&exe);
    cmd.creation_flags(CREATE_NO_WINDOW);
    if up {
        // WireGuard for Windows only accepts names of 1-32 characters from this set.
        let valid = !name.is_empty()
            && name.len() <= 32
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_=+.-".contains(c));
        if !valid {
            return Err(format!(
                "\"{name}\" is not a valid tunnel name (up to 32 characters: letters, digits, _ = + . -)"
            ));
        }
        let Some(config) = config_for_service(name) else {
            return Err(format!("no configuration found for \"{name}\" in the WireGuard app"));
        };
        cmd.arg("/installtunnelservice").arg(config);
    } else {
        cmd.arg("/uninstalltunnelservice").arg(name);
    }
    let out = cmd.output().map_err(|e| {
        format!("Could not run {}: {e} (is WireGuard for Windows installed?)", exe.display())
    })?;
    if !out.status.success() {
        let detail = last_lines(&String::from_utf8_lossy(&out.stderr), 2);
        let code = out.status.code().map_or(String::new(), |c| format!(" (exit code {c})"));
        return Err(if detail.is_empty() {
            format!("wireguard.exe failed{code}; check that wgctui runs as Administrator")
        } else {
            detail
        });
    }
    // The service is created and started asynchronously: wait for the expected state.
    for _ in 0..40 {
        let state = service_state(name);
        let done = if up {
            state == Some(ServiceState::Running)
        } else {
            state.is_none()
        };
        if done {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(250));
    }
    Err(if up {
        "the tunnel service did not start (see the WireGuard log or Event Viewer)".to_string()
    } else {
        "the tunnel service did not stop".to_string()
    })
}

/// Read the `.conf` files and run `wg show all dump` on a worker thread. Doing this on the draw
/// thread froze the menu animation whenever the status was refreshed.
pub fn spawn_refresh(id: u64, tx: Sender<Msg>) {
    thread::spawn(move || {
        let at = Instant::now();
        let result = load_tunnels().map(|tunnels| Snapshot { tunnels, at });
        let _ = tx.send(Msg::Snapshot(id, result));
    });
}

/// If we are not root, relaunch with sudo (it prompts for a password before opening the TUI).
#[cfg(unix)]
pub fn ensure_root() {
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("Could not locate the executable: {e}");
            std::process::exit(1);
        }
    };
    let err = Command::new("sudo")
        .arg(exe)
        .args(std::env::args().skip(1))
        .exec();
    eprintln!(
        "Root privileges are required to read {} and use wg-quick. Run with sudo. ({err})",
        wg_dir().display()
    );
    std::process::exit(1);
}

#[cfg(windows)]
#[link(name = "shell32")]
extern "system" {
    fn IsUserAnAdmin() -> i32;
}

/// If we are not Administrator, relaunch elevated (UAC prompt) in a new console window and wait
/// for it, the Windows counterpart of the `sudo` relaunch on Linux.
#[cfg(windows)]
pub fn ensure_root() {
    if unsafe { IsUserAnAdmin() } != 0 {
        return;
    }
    let exe = match std::env::current_exe() {
        Ok(e) => e,
        Err(e) => {
            eprintln!("Could not locate the executable: {e}");
            std::process::exit(1);
        }
    };
    // PowerShell single-quoted strings: a quote is escaped by doubling it.
    let q = |s: &str| format!("'{}'", s.replace('\'', "''"));
    let args: Vec<String> = std::env::args().skip(1).map(|a| q(&a)).collect();
    let mut script = format!("Start-Process -FilePath {} -Verb RunAs -Wait", q(&exe.to_string_lossy()));
    if !args.is_empty() {
        script.push_str(&format!(" -ArgumentList {}", args.join(",")));
    }
    match Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .status()
    {
        Ok(st) if st.success() => std::process::exit(0),
        _ => {
            eprintln!(
                "Administrator privileges are required to manage WireGuard tunnels. \
                 Accept the UAC prompt or run wgctui from a terminal opened as Administrator."
            );
            std::process::exit(1);
        }
    }
}

/// Local time in HH:MM:SS format (without additional dependencies).
#[cfg(unix)]
pub fn clock() -> String {
    unsafe {
        let mut t: libc::time_t = 0;
        libc::time(&mut t);
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&t, &mut tm);
        format!("{:02}:{:02}:{:02}", tm.tm_hour, tm.tm_min, tm.tm_sec)
    }
}

#[cfg(windows)]
#[repr(C)]
#[derive(Default)]
struct SystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetLocalTime(out: *mut SystemTime);
}

/// Local time in HH:MM:SS format (without additional dependencies).
#[cfg(windows)]
pub fn clock() -> String {
    let mut t = SystemTime::default();
    unsafe { GetLocalTime(&mut t) };
    format!("{:02}:{:02}:{:02}", t.hour, t.minute, t.second)
}

