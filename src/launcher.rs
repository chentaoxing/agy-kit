// Start Google Antigravity with a private debug port and keep the overlay attached.
//
// Antigravity is Electron 44 (a Chromium app), NOT WebView2. The debug port is therefore passed as a
// native Chromium switch straight to the executable — `Antigravity.exe --remote-debugging-port=<port>`
// — instead of the WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS env var copilot-kit/cline-kit use for their
// Tauri/WebView2 hosts. The hub UI itself is served at https://127.0.0.1:<dynamic-port>/ by the
// bundled language_server.exe; we match injected pages by host (see cdp.rs).
use crate::cdp;
use crate::config::{self, Config};
use crate::dict;
use crate::payload;
use std::collections::HashMap;
use std::net::TcpListener;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const APP_IMAGE: &str = "Antigravity.exe";
pub const APP_PROCESS: &str = "Antigravity";
// The agent engine the app spawns; killed with the app so a relaunch reattaches on a fresh port.
#[allow(dead_code)]
pub const LS_IMAGE: &str = "language_server.exe";

#[cfg(windows)]
const DETACHED_PROCESS: u32 = 0x0000_0008;
#[cfg(windows)]
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

fn ps(script: &str) -> String {
    #[cfg(windows)]
    {
        let out = Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", script])
            .output();
        match out {
            Ok(o) => String::from_utf8_lossy(&o.stdout).to_string(),
            Err(_) => String::new(),
        }
    }
    #[cfg(not(windows))]
    {
        let _ = script;
        String::new()
    }
}

pub fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr().map(|a| a.port()))
        .unwrap_or(0)
}

pub fn app_running() -> bool {
    ps(&format!(
        "(Get-Process -Name {} -ErrorAction SilentlyContinue | Measure-Object).Count",
        APP_PROCESS
    ))
    .trim()
    .parse::<u32>()
    .map(|n| n > 0)
    .unwrap_or(false)
}

/// The language_server helper can outlive the UI window briefly; treat it as "still up".
pub fn ls_running() -> bool {
    ps("(Get-Process -Name language_server -ErrorAction SilentlyContinue | Measure-Object).Count")
    .trim()
    .parse::<u32>()
    .map(|n| n > 0)
    .unwrap_or(false)
}

pub fn kill_app_tree() {
    ps(&format!(
        "Stop-Process -Name {} -Force -EA SilentlyContinue; Stop-Process -Name language_server -Force -EA SilentlyContinue",
        APP_PROCESS
    ));
}

pub fn running_path() -> Option<String> {
    let out = ps(&format!(
        "(Get-Process -Name {} -ErrorAction SilentlyContinue | Where-Object {{ $_.Path }} | Select-Object -First 1).Path",
        APP_PROCESS
    ));
    let p = out.trim().trim_matches('"').to_string();
    if !p.is_empty() && std::path::Path::new(&p).exists() {
        Some(p)
    } else {
        None
    }
}

fn registry_path() -> Option<String> {
    let script = r#"$r=@('HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall','HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall','HKLM:\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall');
foreach($k in $r){Get-ChildItem $k -EA SilentlyContinue|%{ $p=Get-ItemProperty $_.PSPath -EA SilentlyContinue; if(($p.DisplayName -eq 'Antigravity' -or $p.DisplayName -like 'Antigravity*') -and $p.InstallLocation){Write-Output $p.InstallLocation}}} "#;
    let out = ps(script);
    for line in out.lines() {
        let l = line.trim().trim_matches('"');
        if l.is_empty() {
            continue;
        }
        let cand = std::path::Path::new(l).join(APP_IMAGE);
        if cand.exists() {
            return Some(cand.to_string_lossy().to_string());
        }
    }
    None
}

fn common_paths() -> Option<String> {
    let mut cands: Vec<String> = Vec::new();
    // NSIS per-user default: %LOCALAPPDATA%\Programs\antigravity\Antigravity.exe
    if let Ok(la) = std::env::var("LOCALAPPDATA") {
        cands.push(format!("{}\\Programs\\antigravity\\{}", la, APP_IMAGE));
        cands.push(format!("{}\\Programs\\Antigravity\\{}", la, APP_IMAGE));
    }
    for drive in ["C:", "D:", "E:"] {
        for base in ["Program Files\\antigravity", "Program Files\\Antigravity", "antigravity"] {
            cands.push(format!("{}\\{}\\{}", drive, base, APP_IMAGE));
        }
    }
    cands.into_iter().find(|c| std::path::Path::new(c).exists())
}

pub fn detect(cfg: &Config) -> (Option<String>, &'static str) {
    if let Some(p) = &cfg.antigravity_path {
        if std::path::Path::new(p).exists() {
            return (Some(p.clone()), "config");
        }
    }
    if let Some(p) = running_path() {
        return (Some(p), "running-process");
    }
    if let Some(p) = registry_path() {
        return (Some(p), "registry");
    }
    if let Some(p) = common_paths() {
        return (Some(p), "common-paths");
    }
    (None, "none")
}

pub fn cdp_up(port: u16) -> bool {
    !cdp::list_targets(port).is_empty()
}

fn spawn_app(path: &str, port: u16) -> std::io::Result<()> {
    // Electron honours the native Chromium switch on the command line. No env var is needed (and
    // would be ignored) because this is a Chromium app, not a WebView2 host.
    Command::new(path)
        .arg(format!("--remote-debugging-port={}", port))
        .current_dir(std::path::Path::new(path).parent().unwrap_or(std::path::Path::new(".")))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}

pub fn wait_cdp(port: u16, secs: u64) -> bool {
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(secs) {
        if cdp_up(port) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(400));
    }
    cdp_up(port)
}

/// Install the payload into every eligible page. Returns (pages, injected_ok).
pub fn install_pages(
    port: u16,
    origin: &str,
    source: &str,
    version: &str,
    page_build: &str,
    registered: &mut HashMap<String, (String, String)>,
) -> (usize, usize) {
    let targets = cdp::page_targets(port, origin);
    let mut ok = 0usize;
    let seen: std::collections::HashSet<String> = targets.iter().filter_map(|t| t.get("id").and_then(|x| x.as_str()).map(String::from)).collect();
    for t in &targets {
        let id = t.get("id").and_then(|x| x.as_str()).unwrap_or("").to_string();
        let wsurl = t.get("webSocketDebuggerUrl").and_then(|x| x.as_str()).unwrap_or("");
        let mut api = match cdp::Api::open(wsurl) {
            Ok(a) => a,
            Err(_) => continue,
        };
        let _ = api.rpc("Runtime.enable", serde_json::json!({}));
        let _ = api.rpc("Page.enable", serde_json::json!({}));

        let prev = registered.get(&id).cloned();
        let current = prev.as_ref().map(|(_, v)| v == version).unwrap_or(false);
        if !current {
            if let Some((sid, _)) = &prev {
                let _ = api.rpc("Page.removeScriptToEvaluateOnNewDocument", serde_json::json!({ "identifier": sid }));
            }
            if let Ok(r) = api.rpc("Page.addScriptToEvaluateOnNewDocument", serde_json::json!({ "source": source })) {
                let sid = r.get("identifier").and_then(|x| x.as_str()).unwrap_or("").to_string();
                registered.insert(id.clone(), (sid, version.to_string()));
            }
        }
        // Ask the page what it already runs; skip re-sending the whole payload to an idle window.
        if current {
            let mut build = String::new();
            if let Ok(r) = api.rpc("Runtime.evaluate", serde_json::json!({ "expression": "String(window.__akitEngineBuild||'')", "returnByValue": true })) {
                build = r.get("result").and_then(|x| x.get("value")).and_then(|x| x.as_str()).unwrap_or("").to_string();
            }
            if build == page_build {
                ok += 1;
                api.close();
                continue;
            }
        }
        if api.rpc("Runtime.evaluate", serde_json::json!({ "expression": source })).is_ok() {
            ok += 1;
        }
        api.close();
    }
    registered.retain(|k, _| seen.contains(k));
    (targets.len(), ok)
}

/// Read (and clear) a language choice the in-app picker left in localStorage, so the resident
/// injector can persist it into config.json. Clearing keeps `akit locales <code>` authoritative.
pub fn consume_language_intent(port: u16, origin: &str) -> String {
    let expr = "(function(){try{var k='agy-kit.language-pending';var v=localStorage.getItem(k);if(v)localStorage.removeItem(k);return v||'';}catch(e){return'';}})()";
    let mut out = String::new();
    for (_url, res) in cdp::each_page(port, origin, |api| api.rpc("Runtime.evaluate", serde_json::json!({ "expression": expr, "returnByValue": true }))) {
        if let Ok(v) = res {
            if let Some(s) = v.get("result").and_then(|x| x.get("value")).and_then(|x| x.as_str()) {
                if !s.is_empty() {
                    out = s.to_string();
                }
            }
        }
    }
    out
}

pub fn start(cfg: &mut Config, restart: bool) -> Result<String, String> {
    let (path, src) = detect(cfg);
    let path = path.ok_or("Antigravity.exe not found — set it with: akit config --antigravity-path \"C:\\path\\Antigravity.exe\"")?;

    let mut port = cfg.port;
    let mut alive = port != 0 && cdp_up(port);

    if !alive && app_running() && !restart {
        return Err(format!(
            "Antigravity is already running but was NOT started with a debug port (detected via {}). Run `akit start --restart` to relaunch it with one.",
            src
        ));
    }
    if restart {
        kill_app_tree();
        // Chromium renderers and the language_server child can hold the profile lock / stale port;
        // wait until the UI and LS are both gone, else the relaunch just focuses the old window.
        for _ in 0..15 {
            if !app_running() && !ls_running() {
                break;
            }
            std::thread::sleep(Duration::from_millis(400));
        }
        alive = false;
    }
    if !alive {
        port = free_port();
        cfg.port = port;
        cfg.antigravity_path = Some(path.clone());
        config::ensure_dirs();
        let _ = config::write(cfg);
        spawn_app(&path, port).map_err(|e| e.to_string())?;
        if !wait_cdp(port, 30) {
            return Err(format!(
                "Antigravity launched (detected via {}) but no CDP endpoint answered on :{} within 30s — the Electron remote-debugging switch may be blocked by this build.",
                src, port
            ));
        }
    }

    // spawn the resident injector (detached), recording its pid
    spawn_injector()?;
    Ok(format!("overlay attached: exe={} detected-via={} debug-port={} (injector spawned)", path, src, port))
}

pub fn spawn_injector() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut cmd = Command::new(exe);
    cmd.arg("__inject").stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    }
    let child = cmd.spawn().map_err(|e| e.to_string())?;
    let _ = std::fs::write(config::injector_pid_file(), child.id().to_string());
    Ok(())
}

/// Inject once into a running Antigravity (no resident process) — used by `akit __once` for
/// one-shot verification without leaving a background injector around.
pub fn inject_once() -> Result<(usize, usize), String> {
    let cfg = config::read();
    if cfg.port == 0 {
        return Err("no port in config; run `akit start` first".into());
    }
    let mut reg: HashMap<String, (String, String)> = HashMap::new();
    let c = payload::compose(&cfg);
    Ok(install_pages(cfg.port, &cfg.page_origin, &c.source, &c.version, &c.page_build, &mut reg))
}

pub fn injector_pid() -> Option<u32> {
    std::fs::read_to_string(config::injector_pid_file()).ok().and_then(|s| s.trim().parse().ok())
}

pub fn stop_injector() -> bool {
    let mut killed = false;
    if let Some(pid) = injector_pid() {
        #[cfg(windows)]
        {
            let _ = Command::new("taskkill.exe").args(["/PID", &pid.to_string(), "/F"]).output();
            killed = true;
        }
        #[cfg(not(windows))]
        {
            let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
            killed = true;
        }
    }
    let _ = std::fs::remove_file(config::injector_pid_file());
    killed
}

/// resident keep-alive loop for the `__inject` subcommand.
pub fn run_injector() {
    let mut registered: HashMap<String, (String, String)> = HashMap::new();
    loop {
        let mut cfg = config::read();
        if cfg.port != 0 {
            let want = consume_language_intent(cfg.port, &cfg.page_origin);
            if !want.is_empty() && dict::is_known(&want) && want != cfg.dictionary {
                cfg.dictionary = want;
                let _ = config::write(&cfg);
            }
            let c = payload::compose(&cfg);
            install_pages(cfg.port, &cfg.page_origin, &c.source, &c.version, &c.page_build, &mut registered);
        }
        std::thread::sleep(Duration::from_secs(4));
    }
}
