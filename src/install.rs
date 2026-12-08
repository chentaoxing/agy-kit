// Windows integration: a no-console launcher (wscript -> hidden `akit start`) and repointing the
// user's Antigravity shortcut(s) at it. Reversible: originals are backed up in config.json and
// restored on uninstall.
use crate::config::{self, Config, Shortcut};
use crate::launcher;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn q(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn run_ps(script: &str) -> Result<String, String> {
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-Command", script])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn lnk_dirs() -> Vec<String> {
    let mut v = Vec::new();
    if let Ok(a) = std::env::var("APPDATA") {
        v.push(PathBuf::from(&a).join("Microsoft\\Windows\\Start Menu\\Programs").to_string_lossy().into_owned());
        v.push(PathBuf::from(&a).join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar").to_string_lossy().into_owned());
        v.push(PathBuf::from(&a).join("Microsoft\\Internet Explorer\\Quick Launch").to_string_lossy().into_owned());
    }
    if let Ok(p) = std::env::var("ProgramData") {
        v.push(PathBuf::from(p).join("Microsoft\\Windows\\Start Menu\\Programs").to_string_lossy().into_owned());
    }
    if let Ok(u) = std::env::var("USERPROFILE") {
        v.push(PathBuf::from(u).join("Desktop").to_string_lossy().into_owned());
    }
    if let Ok(p) = std::env::var("PUBLIC") {
        v.push(PathBuf::from(p).join("Desktop").to_string_lossy().into_owned());
    }
    v
}

fn scan_shortcuts() -> Vec<Shortcut> {
    let dirs: Vec<String> = lnk_dirs().into_iter().filter(|d| PathBuf::from(d).exists()).collect();
    if dirs.is_empty() {
        return Vec::new();
    }
    let arr = dirs.iter().map(|d| q(d)).collect::<Vec<_>>().join(",");
    let script = format!(
        "$dirs=@({arr});$sh=New-Object -ComObject WScript.Shell;foreach($d in $dirs){{Get-ChildItem -LiteralPath $d -Filter *.lnk -Recurse -EA SilentlyContinue|ForEach-Object{{try{{$sc=$sh.CreateShortcut($_.FullName);Write-Output ($_.FullName+[char]9+$sc.TargetPath+[char]9+$sc.Arguments)}}catch{{}}}}}}",
        arr = arr
    );
    let out = run_ps(&script).unwrap_or_default();
    out.lines()
        .map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            Shortcut { lnk: p.first().unwrap_or(&"").to_string(), target: p.get(1).unwrap_or(&"").to_string(), args: p.get(2).unwrap_or(&"").to_string() }
        })
        .filter(|s| !s.lnk.is_empty())
        .collect()
}

fn read_shortcut(lnk: &str) -> (String, String) {
    let script = format!(
        "$sh=New-Object -ComObject WScript.Shell;$o=$sh.CreateShortcut({l});Write-Output ($o.TargetPath+[char]9+$o.Arguments)",
        l = q(lnk)
    );
    let out = run_ps(&script).unwrap_or_default();
    let line = out.lines().next().unwrap_or("");
    let p: Vec<&str> = line.split('\t').collect();
    (p.first().unwrap_or(&"").to_string(), p.get(1).unwrap_or(&"").to_string())
}

fn set_shortcut(lnk: &str, target: &str, args: &str, icon: &str, workdir: &str, desc: &str) -> Result<(), String> {
    let script = format!(
        "$sh=New-Object -ComObject WScript.Shell;$o=$sh.CreateShortcut({lnk});$o.TargetPath={t};$o.Arguments={a};$o.IconLocation={i};$o.WorkingDirectory={w};$o.Description={d};$o.Save();Write-Output ok",
        lnk = q(lnk), t = q(target), a = q(args), i = q(icon), w = q(workdir), d = q(desc)
    );
    run_ps(&script).map(|_| ())
}

// wscript reads .vbs as ANSI unless it is UTF-16LE with a BOM; without it a non-ASCII install path
// (e.g. a Chinese username) silently breaks the launcher.
fn write_vbs(vbs: &PathBuf, exe: &str) -> Result<(), String> {
    let content = format!(
        "' agy-kit launcher - starts Google Antigravity with the overlay, no console window\nSet sh = CreateObject(\"WScript.Shell\")\nsh.Run \"\"\"{}\"\" start\", 0, False\n",
        exe
    );
    let mut bytes: Vec<u8> = vec![0xFF, 0xFE];
    for u in content.encode_utf16() {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    fs::write(vbs, bytes).map_err(|e| e.to_string())
}

pub struct Report {
    pub exe: String,
    pub launcher_vbs: String,
    pub hooked: Vec<String>,
    pub already: Vec<String>,
    pub created: Option<String>,
    pub failed: Vec<(String, String)>,
    pub scanned: usize,
}

pub fn install(cfg: &mut Config) -> Result<Report, String> {
    let (found, _) = launcher::detect(cfg);
    let app = found.ok_or("Antigravity.exe not found; set it with `akit config --antigravity-path ...`")?;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_path = exe.to_string_lossy().into_owned();
    config::ensure_dirs();
    let vbs = config::config_dir().join("launch-agy-kit.vbs");
    write_vbs(&vbs, &exe_path)?;
    let vbs_path = vbs.to_string_lossy().into_owned();
    let app_lower = app.to_lowercase();
    let vbs_lower = vbs_path.to_lowercase();
    let wscript = "C:\\Windows\\System32\\wscript.exe";
    let app_dir = std::path::Path::new(&app).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();

    let mut backup: std::collections::HashMap<String, Shortcut> = cfg
        .original_shortcuts
        .iter()
        .map(|s| (s.lnk.to_lowercase(), s.clone()))
        .collect();

    let seen = scan_shortcuts();
    let mut hooked = Vec::new();
    let mut already = Vec::new();
    let mut failed = Vec::new();
    for s in &seen {
        let raw = s.target.to_lowercase() == app_lower;
        let ours = s.args.to_lowercase().contains(&vbs_lower);
        if !raw && !ours {
            continue;
        }
        if ours {
            already.push(s.lnk.clone());
            continue;
        }
        let key = s.lnk.to_lowercase();
        backup.entry(key).or_insert_with(|| {
            let (t, a) = read_shortcut(&s.lnk);
            Shortcut { lnk: s.lnk.clone(), target: t, args: a }
        });
        match set_shortcut(&s.lnk, wscript, &format!("\"{}\"", vbs_path), &format!("{},0", app), &app_dir, "Antigravity (agy-kit)") {
            Ok(()) => hooked.push(s.lnk.clone()),
            Err(e) => failed.push((s.lnk.clone(), e)),
        }
    }

    let mut created = None;
    if hooked.is_empty() && already.is_empty() {
        let lnk = std::env::var("APPDATA")
            .map(|a| PathBuf::from(a).join("Microsoft\\Windows\\Start Menu\\Programs\\Antigravity (agy-kit).lnk"))
            .map_err(|e| e.to_string())?;
        let lp = lnk.to_string_lossy().into_owned();
        set_shortcut(&lp, wscript, &format!("\"{}\"", vbs_path), &format!("{},0", app), &app_dir, "Antigravity (agy-kit)")?;
        created = Some(lp.clone());
        hooked.push(lp);
    }

    cfg.original_shortcuts = backup.values().cloned().collect();
    cfg.vbs_path = Some(vbs_path.clone());
    cfg.shortcut_path = already.clone().into_iter().chain(hooked.clone()).next().or(created.clone());
    config::write(cfg).map_err(|e| e.to_string())?;

    Ok(Report { exe: app, launcher_vbs: vbs_path, hooked, already, created, failed, scanned: seen.len() })
}

pub fn uninstall(cfg: &mut Config) -> Result<Vec<String>, String> {
    let mut restored = Vec::new();
    for s in &cfg.original_shortcuts {
        let icon = format!("{},0", s.target);
        let dir = std::path::Path::new(&s.target).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        if set_shortcut(&s.lnk, &s.target, &s.args, &icon, &dir, "").is_ok() {
            restored.push(s.lnk.clone());
        }
    }
    // A shortcut we created (no original to restore): repoint it at the plain exe rather than delete
    // it, so nothing is permanently removed from the user's Start Menu.
    if let Some(p) = &cfg.shortcut_path {
        if !restored.iter().any(|r| r == p) {
            if let Some(app) = &cfg.antigravity_path {
                let icon = format!("{},0", app);
                let dir = std::path::Path::new(app).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
                if set_shortcut(p, app, "", &icon, &dir, "Antigravity").is_ok() {
                    restored.push(format!("repointed {}", p));
                }
            }
        }
    }
    if let Some(vbs) = &cfg.vbs_path {
        let _ = fs::remove_file(vbs); // our own artifact under %APPDATA%\agy-kit, not user data
    }
    cfg.original_shortcuts.clear();
    cfg.vbs_path = None;
    cfg.shortcut_path = None;
    config::write(cfg).map_err(|e| e.to_string())?;
    Ok(restored)
}
