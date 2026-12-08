// akit — CLI for the agy-kit runtime overlay.
mod cdp;
mod config;
mod dict;
mod install;
mod launcher;
mod payload;

use config::Config;
use std::env;

fn flag(args: &[String], name: &str) -> Option<String> {
    let pat = format!("--{}=", name);
    for a in args {
        if let Some(v) = a.strip_prefix(&pat) {
            return Some(v.to_string());
        }
    }
    None
}
fn has(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == &format!("--{}", name))
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("help");
    let rest = &args[2..];
    let r = match cmd {
        "start" => cmd_start(rest),
        "stop" => cmd_stop(),
        "status" => cmd_status(),
        "doctor" => cmd_doctor(),
        "locales" => cmd_locales(rest),
        "dict" => cmd_dict(),
        "config" => cmd_config(rest),
        "feature" => cmd_feature(rest),
        "about" => cmd_about(),
        "install" => cmd_install(),
        "uninstall" => cmd_uninstall(),
        "__once" => cmd_once(),
        "__inject" => {
            launcher::run_injector();
            Ok(())
        }
        "help" | "--help" | "-h" => {
            usage();
            Ok(())
        }
        other => Err(format!("unknown command: {}\n", other)),
    };
    match r {
        Ok(()) => {}
        Err(e) => {
            eprintln!("error: {}", e);
            std::process::exit(1);
        }
    }
}

fn usage() {
    println!(
        "agy-kit (akit) — Google Antigravity desktop app enhancement overlay\n\
         \n\
         usage: akit <command>\n\
         \n\
         commands:\n\
           start [--restart]     launch Antigravity with a debug port + attach the overlay (spawns injector)\n\
           stop                  stop the background injector (Antigravity itself is untouched)\n\
           status                detected path, debug port, injector, page count\n\
           doctor                ask the live window what overlay is really running\n\
           locales [code]        list interface languages, or switch (e.g. `akit locales zh-CN` / `none`)\n\
           dict                  active dictionary stats (entries / rules / prefixes, version)\n\
           config [--k=v ...]    inspect or set: --antigravity-path, --port, --page-origin, --dictionary\n\
           feature enable|disable|list <id>  toggle overlay features (language-picker / context-meter / sidebar-projects)\n\
           about                 version, non-official notice, and how to support the project\n\
           install               repoint your Antigravity shortcut(s) to launch with the overlay\n\
           uninstall             restore the original shortcut(s)\n\
           __inject              (internal) resident keep-alive injector loop\n"
    );
}

fn cmd_start(rest: &[String]) -> Result<(), String> {
    let mut cfg = config::read();
    let restart = has(rest, "restart");
    let msg = launcher::start(&mut cfg, restart)?;
    println!("{}", msg);
    if !cfg.hint_language_shown {
        println!("hint: pick a language with `akit locales <code>` (default zh-CN) — apply within ~4s, no restart.");
        cfg.hint_language_shown = true;
        let _ = config::write(&cfg);
    }
    Ok(())
}

fn cmd_stop() -> Result<(), String> {
    if launcher::stop_injector() {
        println!("stopped the injector; Antigravity keeps running.");
    } else {
        println!("no injector was running.");
    }
    Ok(())
}

fn cmd_status() -> Result<(), String> {
    let cfg = config::read();
    let (path, src) = launcher::detect(&cfg);
    println!("antigravity exe  : {} ({})", path.unwrap_or_else(|| "not found".into()), src);
    println!("debug port       : {}", if cfg.port != 0 { cfg.port.to_string() } else { "-".into() });
    println!("cdp responding   : {}", if cfg.port != 0 && launcher::cdp_up(cfg.port) { "yes" } else { "no" });
    println!("app running      : {}", launcher::app_running());
    println!("injector pid     : {:?}", launcher::injector_pid());
    println!("dictionary       : {}", cfg.dictionary);
    if cfg.port != 0 {
        let pages = cdp::page_targets(cfg.port, &cfg.page_origin);
        println!("eligible pages   : {}", pages.len());
    }
    Ok(())
}

fn cmd_doctor() -> Result<(), String> {
    let cfg = config::read();
    if cfg.port == 0 || !launcher::cdp_up(cfg.port) {
        return Err("no live CDP endpoint — run `akit start` first.".into());
    }
    let composed = payload::compose(&cfg);
    println!("expected build   : {}", composed.page_build);
    println!("dictionary       : {} ({} entries, {} rules, {} prefixes, v{})", cfg.dictionary, composed.entries, composed.rules, composed.prefixes, composed.dict_version);
    let probe = "(function(){try{return JSON.stringify({build:String(window.__akitEngineBuild||''),locale:String(window.__akitLocale||''),version:(window.__akitEngineVersion||0),locales:(window.__akitLocales?window.__akitLocales():[]),stats:window.__akitStats||null,feats:window.__akitFeatureState||null});}catch(e){return '{\"err\":'+JSON.stringify(String(e))+'}';}})()";
    let results = cdp::each_page(cfg.port, &cfg.page_origin, |api| {
        api.rpc("Runtime.evaluate", serde_json::json!({ "expression": probe, "returnByValue": true }))
    });
    if results.is_empty() {
        return Err("no eligible 127.0.0.1 hub page found on the debug port.".into());
    }
    for (url, res) in results {
        match res {
            Ok(v) => {
                let s = v.get("result").and_then(|x| x.get("value")).and_then(|x| x.as_str()).unwrap_or("{}");
                let j: serde_json::Value = serde_json::from_str(s).unwrap_or(serde_json::json!({}));
                let build = j.get("build").and_then(|x| x.as_str()).unwrap_or("");
                let status = if build == composed.page_build { "OK (current)" } else if build.is_empty() { "NOT INSTALLED" } else { "STALE" };
                let stats = j.get("stats").cloned().unwrap_or(serde_json::json!(null));
                let feats = j.get("feats").cloned().unwrap_or(serde_json::json!(null));
                println!("  {} -> {}", url, status);
                println!("    build={} locale={} stats={}", build, j.get("locale").and_then(|x| x.as_str()).unwrap_or("-"), stats);
                println!("    features={}", feats);
            }
            Err(e) => println!("  {} -> ERR {}", url, e),
        }
    }
    Ok(())
}

fn cmd_locales(rest: &[String]) -> Result<(), String> {
    let mut cfg = config::read();
    if let Some(code) = rest.first() {
        if !dict::is_known(code) {
            return Err(format!("unknown language '{}'; available: {}", code, dict::available().join(", ")));
        }
        cfg.dictionary = code.clone();
        config::write(&cfg).map_err(|e| e.to_string())?;
        let live = cfg.port != 0 && launcher::cdp_up(cfg.port);
        if live {
            let c = payload::compose(&cfg);
            let mut reg = std::collections::HashMap::new();
            launcher::install_pages(cfg.port, &cfg.page_origin, &c.source, &c.version, &c.page_build, &mut reg);
            println!("language -> {} (applied; open windows update within ~4s)", code);
        } else {
            println!("language -> {} (will apply on next `akit start`)", code);
        }
        return Ok(());
    }
    println!("bundled interface languages:");
    for ch in dict::choices() {
        let active = if cfg.dictionary == ch.code { "   <= active" } else { "" };
        if ch.off {
            println!("  {:6} {:14} (translation off){}", ch.code, ch.native, active);
        } else {
            println!("  {:6} {:14} {:>4} strings{}", ch.code, ch.native, ch.strings, active);
        }
    }
    Ok(())
}

fn cmd_dict() -> Result<(), String> {
    let cfg = config::read();
    let c = payload::compose(&cfg);
    println!("active language   : {}", cfg.dictionary);
    println!("dictionary version: {}", c.dict_version);
    println!("entries           : {}", c.entries);
    println!("rules             : {}", c.rules);
    println!("prefixes          : {}", c.prefixes);
    println!("payload version   : {}", c.version);
    println!("payload size      : {} bytes", c.source.len());
    Ok(())
}

fn cmd_install() -> Result<(), String> {
    let mut cfg = config::read();
    let r = install::install(&mut cfg)?;
    println!("Antigravity exe  : {}", r.exe);
    println!("launcher vbs     : {}", r.launcher_vbs);
    println!("scanned          : {} shortcut(s)", r.scanned);
    if !r.hooked.is_empty() {
        println!("repointed:");
        for p in &r.hooked {
            println!("  {}", p);
        }
    }
    if !r.already.is_empty() {
        println!("already routed:");
        for p in &r.already {
            println!("  {}", p);
        }
    }
    if let Some(c) = &r.created {
        println!("created: {}", c);
    }
    for (p, e) in &r.failed {
        println!("FAILED {}: {}", p, e);
    }
    println!("\nDouble-click your Antigravity shortcut to launch with the overlay. Restore with `akit uninstall`.");
    Ok(())
}

fn cmd_uninstall() -> Result<(), String> {
    let mut cfg = config::read();
    let restored = install::uninstall(&mut cfg)?;
    if restored.is_empty() {
        println!("nothing was installed.");
    } else {
        println!("restored:");
        for p in &restored {
            println!("  {}", p);
        }
    }
    Ok(())
}

fn cmd_about() -> Result<(), String> {
    println!("agy-kit v{} — unofficial runtime overlay for the Google Antigravity desktop app.", env!("CARGO_PKG_VERSION"));
    println!("Not affiliated with, endorsed by, or part of Google. No patched binary.");
    println!("Languages: zh-CN (proofread reference) + zh-TW / ja / ko / vi.");
    println!();
    println!("Support the project — completely voluntary, and it never affects any feature:");
    println!("  GitHub Sponsors : https://github.com/sponsors/chentaoxing");
    println!();
    println!("你的每一份支持，都让 agy-kit 慢慢做得更好。谢谢。");
    Ok(())
}

fn cmd_once() -> Result<(), String> {
    let (pages, ok) = launcher::inject_once()?;
    println!("injected once: {}/{} pages", ok, pages);
    Ok(())
}

fn cmd_feature(rest: &[String]) -> Result<(), String> {
    let mut cfg = config::read();
    let action = rest.first().map(|s| s.as_str()).unwrap_or("list");
    let known = ["language-picker", "context-meter", "sidebar-projects"];
    if action == "list" {
        println!("features (absent => default on):");
        for k in known {
            println!("  {:18} = {}", k, cfg.features.get(k).cloned().unwrap_or(true));
        }
        return Ok(());
    }
    let id = rest.get(1).map(|s| s.as_str()).ok_or("usage: akit feature <enable|disable> <id>")?;
    if !known.contains(&id) {
        return Err(format!("unknown feature '{}'; known: {}", id, known.join(", ")));
    }
    match action {
        "enable" => { cfg.features.insert(id.to_string(), true); }
        "disable" => { cfg.features.insert(id.to_string(), false); }
        _ => return Err("usage: akit feature <enable|disable|list> <id>".into()),
    }
    config::write(&cfg).map_err(|e| e.to_string())?;
    let live = cfg.port != 0 && launcher::cdp_up(cfg.port);
    if live {
        let c = payload::compose(&cfg);
        let mut reg = std::collections::HashMap::new();
        launcher::install_pages(cfg.port, &cfg.page_origin, &c.source, &c.version, &c.page_build, &mut reg);
    }
    println!("feature {} {} (applied{}).", id, action, if live { " now" } else { " on next start" });
    Ok(())
}

fn cmd_config(rest: &[String]) -> Result<(), String> {
    let mut cfg: Config = config::read();
    let mut changed = false;
    if let Some(p) = flag(rest, "antigravity-path") {
        cfg.antigravity_path = Some(p);
        changed = true;
    }
    if let Some(p) = flag(rest, "port") {
        cfg.port = p.parse::<u16>().map_err(|_| "bad --port")?;
        changed = true;
    }
    if let Some(p) = flag(rest, "page-origin") {
        cfg.page_origin = p;
        changed = true;
    }
    if let Some(p) = flag(rest, "dictionary") {
        if !dict::is_known(&p) {
            return Err(format!("unknown language '{}'", p));
        }
        cfg.dictionary = p;
        changed = true;
    }
    if let Some(p) = flag(rest, "context-limit") {
        cfg.context_limit = p.parse::<u64>().map_err(|_| "bad --context-limit")?;
        changed = true;
    }
    if changed {
        config::write(&cfg).map_err(|e| e.to_string())?;
        println!("config written to {}", config::config_file().display());
    }
    println!("{}", serde_json::to_string_pretty(&cfg).unwrap());
    Ok(())
}
