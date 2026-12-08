// Dictionary loading, validation and merging.
// Precedence (low -> high): bundled JSON, cached remote JSON, user local override JSON.
// Same shape as copilot-kit: { version, language, entries: {en: text}, prefixes: [{from,to}], rules: [{pattern,out}] }
use crate::config;
use serde_json::{json, Value};
use std::fs;

pub const NONE: &str = "none";

fn read_json(p: &std::path::Path) -> Option<Value> {
    fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok())
}
fn version_of(v: &Value) -> i64 {
    v.get("version").and_then(|x| x.as_i64()).unwrap_or(0)
}

pub fn bundled(name: &str) -> Option<Value> {
    let text = match name {
        "zh-CN" => include_str!("../assets/dictionaries/zh-CN.json"),
        "zh-TW" => include_str!("../assets/dictionaries/zh-TW.json"),
        "ja" => include_str!("../assets/dictionaries/ja.json"),
        "ko" => include_str!("../assets/dictionaries/ko.json"),
        "vi" => include_str!("../assets/dictionaries/vi.json"),
        _ => return None,
    };
    serde_json::from_str(text).ok()
}

pub fn available() -> Vec<String> {
    // Bundled dictionaries compiled into the binary. zh-CN is the complete, proofread reference;
    // the others are machine-assisted core coverage (see each file's "note").
    vec!["zh-CN".into(), "zh-TW".into(), "ja".into(), "ko".into(), "vi".into()]
}

pub fn is_known(name: &str) -> bool {
    name == NONE || available().iter().any(|x| x == name)
}

fn none_dictionary() -> Value {
    json!({
        "version": 0,
        "language": NONE,
        "label": "English (no replacement)",
        "entries": {},
        "prefixes": [],
        "rules": []
    })
}

/// Heuristic guard for catastrophic backtracking in a rule pattern: a quantified group whose body
/// already ends in a quantifier, or alternates between quantified atoms — (a+)+ / (a+|b)+ / (a{2,})+.
/// (The live timing probe from cline-kit is not ported: Rust's regex engine differs from the JS one
/// the overlay runs, so measuring here proves little. Shape + anchoring is the gate instead.)
fn nested_quantifier(pattern: &str) -> bool {
    let s: String = {
        let mut out = String::new();
        let mut esc = false;
        for ch in pattern.chars() {
            if esc {
                out.push(' ');
                esc = false;
            } else if ch == '\\' {
                out.push(' ');
                esc = true;
            } else {
                out.push(ch);
            }
        }
        out
    };
    let b: Vec<char> = s.chars().collect();
    for i in 0..b.len().saturating_sub(1) {
        if b[i] != ')' {
            continue;
        }
        let q = b[i + 1];
        if q != '*' && q != '+' && q != '{' {
            continue;
        }
        let mut depth = 0i32;
        let mut j = i as i32;
        while j >= 0 {
            if b[j as usize] == ')' {
                depth += 1;
            } else if b[j as usize] == '(' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            j -= 1;
        }
        if j < 0 {
            continue;
        }
        let body: String = b[(j as usize + 1)..i].iter().collect();
        let body = body.trim_end();
        if body.ends_with('*') || body.ends_with('+') || body.ends_with('}') {
            return true;
        }
        if let Some(pipe) = body.find('|') {
            if body[pipe..].contains('*') || body[pipe..].contains('+') {
                return true;
            }
        }
    }
    false
}

pub fn validate(d: &Value) -> bool {
    let obj = match d.as_object() {
        Some(o) => o,
        None => return false,
    };
    if !obj.contains_key("version") {
        return false;
    }
    let entries = match obj.get("entries").and_then(|x| x.as_object()) {
        Some(e) => e,
        None => return false,
    };
    if entries.len() > 20000 {
        return false;
    }
    for (k, v) in entries {
        if k.chars().count() > 400 {
            return false;
        }
        if !v.is_string() || v.as_str().map(|s| s.chars().count() > 400).unwrap_or(true) {
            return false;
        }
    }
    if let Some(rules) = obj.get("rules").and_then(|x| x.as_array()) {
        for r in rules {
            let pat = match r.get("pattern").and_then(|x| x.as_str()) {
                Some(p) => p,
                None => return false,
            };
            let out = match r.get("out").and_then(|x| x.as_str()) {
                Some(o) => o,
                None => return false,
            };
            if pat.chars().count() > 200 || out.chars().count() > 200 {
                return false;
            }
            if !pat.starts_with('^') || !pat.ends_with('$') {
                return false; // must be anchored
            }
            if nested_quantifier(pat) {
                return false;
            }
        }
    } else if obj.contains_key("rules") && !obj["rules"].is_array() {
        return false;
    }
    if let Some(prefixes) = obj.get("prefixes").and_then(|x| x.as_array()) {
        for p in prefixes {
            let from = match p.get("from").and_then(|x| x.as_str()) {
                Some(v) => v,
                None => return false,
            };
            let to = match p.get("to").and_then(|x| x.as_str()) {
                Some(v) => v,
                None => return false,
            };
            if from.chars().count() > 100 || to.chars().count() > 100 {
                return false;
            }
        }
    } else if obj.contains_key("prefixes") && !obj["prefixes"].is_array() {
        return false;
    }
    true
}

fn merge_in(base: &mut Value, extra: &Value) {
    let newver = version_of(extra).max(version_of(base));
    if let (Some(b), Some(e)) = (base.as_object_mut(), extra.as_object()) {
        b.insert("version".into(), json!(newver));
        let be = b.entry("entries").or_insert_with(|| json!({}));
        if let (Some(beo), Some(eo)) = (be.as_object_mut(), e.get("entries").and_then(|x| x.as_object())) {
            for (k, v) in eo {
                beo.insert(k.clone(), v.clone());
            }
        }
        let bp = b.entry("prefixes").or_insert_with(|| json!([]));
        if let (Some(bpa), Some(eps)) = (bp.as_array_mut(), e.get("prefixes").and_then(|x| x.as_array())) {
            for p in eps {
                let from = p.get("from").and_then(|x| x.as_str()).unwrap_or("");
                if !bpa.iter().any(|x| x.get("from").and_then(|y| y.as_str()) == Some(from)) {
                    bpa.push(p.clone());
                }
            }
        }
        let br = b.entry("rules").or_insert_with(|| json!([]));
        if let (Some(bra), Some(ers)) = (br.as_array_mut(), e.get("rules").and_then(|x| x.as_array())) {
            for r in ers {
                let pat = r.get("pattern").and_then(|x| x.as_str()).unwrap_or("");
                if !bra.iter().any(|x| x.get("pattern").and_then(|y| y.as_str()) == Some(pat)) {
                    bra.push(r.clone());
                }
            }
        }
    }
}

pub fn load(cfg: &config::Config) -> Value {
    let name = &cfg.dictionary;
    if name == NONE {
        return none_dictionary();
    }
    let mut dict = bundled(name).unwrap_or_else(|| json!({"version":0,"language":name,"entries":{},"prefixes":[],"rules":[]}));
    if let Some(cached) = read_json(&config::cached_dict_file(name)) {
        if validate(&cached) && version_of(&cached) > version_of(&dict) {
            merge_in(&mut dict, &cached);
        }
    }
    if let Some(local) = read_json(&config::local_dict_file(name)) {
        if validate(&local) {
            merge_in(&mut dict, &local);
        }
    }
    dict
}

/// Native script name for each locale — readable whatever language the UI is currently in.
pub fn native_name(code: &str) -> String {
    match code {
        NONE => "English".to_string(),
        "zh-CN" => "简体中文".to_string(),
        "zh-TW" => "繁體中文".to_string(),
        "ja" => "日本語".to_string(),
        "ko" => "한국어".to_string(),
        "vi" => "Tiếng Việt".to_string(),
        _ => code.to_string(),
    }
}

pub struct Choice {
    pub code: String,
    pub native: String,
    pub strings: usize,
    pub version: i64,
    pub off: bool,
}

pub fn choices() -> Vec<Choice> {
    let mut out = vec![Choice { code: NONE.into(), native: native_name(NONE), strings: 0, version: 0, off: true }];
    let mut codes = available();
    codes.sort();
    for code in codes {
        let d = bundled(&code).unwrap_or(json!({}));
        let n = d.get("entries").and_then(|x| x.as_object()).map(|o| o.len()).unwrap_or(0);
        let v = d.get("version").and_then(|x| x.as_i64()).unwrap_or(0);
        out.push(Choice { code: code.clone(), native: native_name(&code), strings: n, version: v, off: false });
    }
    out
}
