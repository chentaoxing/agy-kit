// Config + paths. Everything lives in %APPDATA%\agy-kit (or ~/.config/agy-kit off Windows).
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

const DIR_NAME: &str = "agy-kit";

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Shortcut {
    pub lnk: String,
    pub target: String,
    pub args: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Config {
    /// Antigravity executable (Antigravity.exe); null = auto-detect on each run.
    pub antigravity_path: Option<String>,
    /// 0 = pick a random free port at launch.
    pub port: u16,
    pub auto_update: bool,
    pub update_url: String,
    pub update_interval_ms: u64,
    pub dictionary: String,
    /// feature id -> bool; absent keys fall back to each feature's default.
    pub features: HashMap<String, bool>,
    /// host of the webview we are willing to inject into. Empty = 127.0.0.1 (Antigravity's hub origin).
    pub page_origin: String,
    /// context-meter fallback window size; 0 = say "limit unknown".
    pub context_limit: u64,
    pub native_meter: String,
    /// installer state
    pub shortcut_path: Option<String>,
    pub vbs_path: Option<String>,
    pub original_shortcuts: Vec<Shortcut>,
    pub last_update_check: u64,
    pub hint_language_shown: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            antigravity_path: None,
            port: 0,
            auto_update: false, // no remote dictionary published yet
            update_url: String::new(),
            update_interval_ms: 24 * 60 * 60 * 1000,
            dictionary: "zh-CN".to_string(),
            features: HashMap::new(),
            page_origin: String::new(), // empty => default 127.0.0.1
            context_limit: 0,
            native_meter: "hide".to_string(),
            shortcut_path: None,
            vbs_path: None,
            original_shortcuts: Vec::new(),
            last_update_check: 0,
            hint_language_shown: false,
        }
    }
}

fn base_dir() -> PathBuf {
    if let Ok(a) = std::env::var("APPDATA") {
        return PathBuf::from(a);
    }
    if let Ok(h) = std::env::var("HOME") {
        return PathBuf::from(h).join(".config");
    }
    if let Ok(u) = std::env::var("USERPROFILE") {
        return PathBuf::from(u).join(".config");
    }
    PathBuf::from(".")
}

pub fn config_dir() -> PathBuf {
    base_dir().join(DIR_NAME)
}
pub fn config_file() -> PathBuf {
    config_dir().join("config.json")
}
pub fn cache_dir() -> PathBuf {
    config_dir().join("cache")
}
pub fn log_dir() -> PathBuf {
    config_dir().join("logs")
}
pub fn injector_pid_file() -> PathBuf {
    config_dir().join("injector.pid")
}
pub fn local_dict_file(name: &str) -> PathBuf {
    config_dir().join(format!("{}.local.json", name))
}
pub fn cached_dict_file(name: &str) -> PathBuf {
    cache_dir().join(format!("{}.json", name))
}

pub fn ensure_dirs() {
    let _ = fs::create_dir_all(config_dir());
    let _ = fs::create_dir_all(cache_dir());
    let _ = fs::create_dir_all(log_dir());
}

pub fn read() -> Config {
    let s = match fs::read_to_string(config_file()) {
        Ok(s) => s,
        Err(_) => return Config::default(),
    };
    serde_json::from_str::<Config>(&s).unwrap_or_default()
}

pub fn write(cfg: &Config) -> std::io::Result<()> {
    ensure_dirs();
    let tmp = config_file().with_extension("json.tmp");
    let body = serde_json::to_string_pretty(cfg).unwrap();
    fs::write(&tmp, body)?;
    fs::rename(&tmp, config_file())
}
