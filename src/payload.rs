// Build the JS source injected into the Antigravity hub page: dictionary + engine + features.
// The composite version lets the injector notice dictionary/feature changes, not just manual bumps.
use crate::dict;
use serde_json::{json, Value};
use crate::config::Config;

pub const ENGINE: &str = include_str!("overlay/engine.js");
pub const LP: &str = include_str!("features/language-picker.js");
pub const CM: &str = include_str!("features/context-meter.js");
pub const SP: &str = include_str!("features/sidebar-projects.js");

fn choices_json() -> Value {
    Value::Array(
        dict::choices()
            .iter()
            .map(|c| json!({ "code": c.code, "native": c.native, "strings": c.strings, "version": c.version, "off": c.off }))
            .collect(),
    )
}

// The picker's own labels are kit chrome, not Antigravity strings, so they don't go through the
// dictionary — they ship as featureText in the language the kit is currently running.
fn feature_text(lang: &str) -> Value {
    match lang {
        "zh-CN" => json!({
            "title": "界面语言",
            "hint": "由 agy-kit 添加。几秒内生效，无需重启。",
            "switching": "切换中…",
            "stalled": "没有程序在应用更改——请先运行 akit start，再点一次。",
            "unsaved": "已即时生效；但后台服务未运行时不会持久化。",
            "offTip": "显示应用原始文字",
            "stringsWord": "条"
        }),
        "zh-TW" => json!({
            "title": "介面語言",
            "hint": "由 agy-kit 新增。幾秒內生效，無需重新啟動。",
            "switching": "切換中…",
            "stalled": "沒有程式在套用變更——請先執行 akit start，再點一次。",
            "unsaved": "已即時生效；但背景服務未執行時不會持久化。",
            "offTip": "顯示應用程式原始文字",
            "stringsWord": "條"
        }),
        "ja" => json!({
            "title": "表示言語",
            "hint": "agy-kit により追加。数秒で反映、再起動不要。",
            "switching": "切り替え中…",
            "stalled": "変更を適用中のプログラムがありません——先に akit start を実行し、もう一度クリックしてください。",
            "unsaved": "即時反映されました；ただしバックグラウンドサービス未実行では永続化されません。",
            "offTip": "アプリの元の文字列を表示",
            "stringsWord": "件"
        }),
        "ko" => json!({
            "title": "인터페이스 언어",
            "hint": "agy-kit에서 추가. 몇 초 내 적용, 재시작 불필요.",
            "switching": "전환 중…",
            "stalled": "변경 사항을 적용 중인 프로그램이 없습니다 — 먼저 akit start를 실행한 후 다시 클릭하세요.",
            "unsaved": "즉시 적용되었습니다; 단, 백그라운드 서비스가 실행 중이 아니면 저장되지 않습니다.",
            "offTip": "앱의 원본 텍스트 표시",
            "stringsWord": "개"
        }),
        "vi" => json!({
            "title": "Ngôn ngữ giao diện",
            "hint": "Do agy-kit thêm. Có hiệu lực sau vài giây, không cần khởi động lại.",
            "switching": "Đang chuyển…",
            "stalled": "Không có chương trình nào đang áp dụng thay đổi — hãy chạy akit start rồi nhấp lại.",
            "unsaved": "Đã có hiệu lực ngay; nhưng sẽ không lưu nếu dịch vụ nền không chạy.",
            "offTip": "Hiển thị văn bản gốc của ứng dụng",
            "stringsWord": "chuỗi"
        }),
        _ => json!({}),
    }
}

fn feature_text_meter(lang: &str) -> Value {
    match lang {
        "zh-CN" => json!({ "label": "上下文", "hit": "缓存命中", "tokens": "tokens", "noLimit": "无上限",
                "left": "剩余", "prompt": "Prompt 额度", "flow": "Flow" }),
        "zh-TW" => json!({ "label": "上下文", "hit": "快取命中", "tokens": "tokens", "noLimit": "無上限",
                "left": "剩餘", "prompt": "Prompt 額度", "flow": "Flow" }),
        "ja" => json!({ "label": "コンテキスト", "hit": "キャッシュヒット", "tokens": "tokens", "noLimit": "上限なし",
                "left": "残り", "prompt": "Prompt クォータ", "flow": "Flow" }),
        "ko" => json!({ "label": "컨텍스트", "hit": "캐시 적중", "tokens": "tokens", "noLimit": "한도 없음",
                "left": "남음", "prompt": "Prompt 할당량", "flow": "Flow" }),
        "vi" => json!({ "label": "ngữ cảnh", "hit": "bộ nhớ đệm khớp", "tokens": "tokens", "noLimit": "không giới hạn",
                "left": "còn lại", "prompt": "hạn mức Prompt", "flow": "Flow" }),
        _ => json!({}),
    }
}

fn feature_text_projects(lang: &str) -> Value {
    match lang {
        "zh-CN" => json!({
            "empty": "尚无对话",
            "current": "当前",
            "open": "打开该项目并新建对话",
            "section": "项目"
        }),
        "zh-TW" => json!({
            "empty": "尚無對話",
            "current": "目前",
            "open": "開啟該專案並新增對話",
            "section": "專案"
        }),
        "ja" => json!({
            "empty": "会話がありません",
            "current": "現在",
            "open": "そのプロジェクトを開いて新しい会話を作成",
            "section": "プロジェクト"
        }),
        "ko" => json!({
            "empty": "대화가 없습니다",
            "current": "현재",
            "open": "해당 프로젝트를 열고 새 대화 만들기",
            "section": "프로젝트"
        }),
        "vi" => json!({
            "empty": "chưa có cuộc trò chuyện",
            "current": "hiện tại",
            "open": "mở dự án đó và tạo cuộc trò chuyện mới",
            "section": "dự án"
        }),
        _ => json!({}),
    }
}

fn sha1_hex(s: &str) -> String {
    let mut h = sha1_smol::Sha1::new();
    h.update(s.as_bytes());
    h.digest().to_string()
}
fn hash(s: &str, n: usize) -> String {
    sha1_hex(s)[..n].to_string()
}
fn version_of(v: &Value) -> i64 {
    v.get("version").and_then(|x| x.as_i64()).unwrap_or(0)
}

pub struct Composed {
    pub source: String,
    pub version: String,
    pub page_build: String,
    pub entries: usize,
    pub rules: usize,
    pub prefixes: usize,
    #[allow(dead_code)]
    pub language: String,
    pub dict_version: i64,
}

pub fn compose(cfg: &Config) -> Composed {
    let mut d = dict::load(cfg);
    let lang = d
        .get("language")
        .and_then(|x| x.as_str())
        .unwrap_or(dict::NONE)
        .to_string();
    let ebuild = hash(ENGINE, 12);
    d["engineBuild"] = json!(ebuild);

    // English keys are identical across locales; store them once and align every other locale to them.
    let keys: Vec<String> = d
        .get("entries")
        .and_then(|x| x.as_object())
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default();
    d["keys"] = json!(keys);

    // Ship every bundled locale so a language click inside the page needs no live process.
    let mut locales = serde_json::Map::new();
    for code in dict::available() {
        if code == lang {
            continue;
        }
        if let Some(od) = dict::bundled(&code) {
            let oentries = od.get("entries").cloned().unwrap_or(json!({}));
            let vals: Vec<Value> = keys
                .iter()
                .map(|k| oentries.get(k).cloned().unwrap_or(Value::String(String::new())))
                .collect();
            locales.insert(
                code.clone(),
                json!({
                    "version": version_of(&od),
                    "entries": vals,
                    "rules": od.get("rules").cloned().unwrap_or(json!([])),
                    "prefixes": od.get("prefixes").cloned().unwrap_or(json!([]))
                }),
            );
        }
    }
    locales.insert(dict::NONE.into(), json!({"version":0,"entries":[],"rules":[],"prefixes":[]}));
    d["locales"] = Value::Object(locales);

    let dict_json = json!(d).to_string().replace('<', "\\u003c");
    let mut parts: Vec<String> = vec![format!("const DICT = {};", dict_json), ENGINE.to_string()];

    // Features run after the engine so window.__akitSetLocale exists. Any feature change flips the
    // body hash, which the injector keys on, so enabling/disabling or reconfiguring hot-swaps.
    let lp_on = *cfg.features.get("language-picker").unwrap_or(&true);
    if lp_on {
        let mut fcfg = json!({
            "current": cfg.dictionary,
            "pendingKey": "agy-kit.language-pending",
            "choices": choices_json(),
            "anchors": ["General", "Appearance", "通用", "Settings", "Preferences"],
            "text": feature_text(&lang)
        });
        let b = format!("{}/{}", hash(LP, 12), hash(&fcfg.to_string(), 8));
        fcfg["__build"] = json!(b);
        let fcfg_json = fcfg.to_string().replace('<', "\\u003c");
        parts.push("window.__akitFeature = window.__akitFeature || {};".to_string());
        parts.push(format!("window.__akitFeature[\"language-picker\"] = {};", fcfg_json));
        parts.push(format!(
            "try {{\n{}\n}} catch (e) {{ try {{ console.error('[agy-kit] feature language-picker failed:', e && e.message); }} catch (_) {{ }} }}",
            LP
        ));
    }

    let cm_on = *cfg.features.get("context-meter").unwrap_or(&true);
    if cm_on {
        let mut cmcfg = json!({
            "glyph": "🎯",
            "contextLimit": cfg.context_limit,
            "text": feature_text_meter(&lang)
        });
        let cb = format!("{}/{}", hash(CM, 12), hash(&cmcfg.to_string(), 8));
        cmcfg["__build"] = json!(cb);
        let cmcfg_json = cmcfg.to_string().replace('<', "\\u003c");
        parts.push("window.__akitFeature = window.__akitFeature || {};".to_string());
        parts.push(format!("window.__akitFeature[\"context-meter\"] = {};", cmcfg_json));
        parts.push(format!(
            "try {{\n{}\n}} catch (e) {{ try {{ console.error('[agy-kit] feature context-meter failed:', e && e.message); }} catch (_) {{ }} }}",
            CM
        ));
    }

    let sp_on = *cfg.features.get("sidebar-projects").unwrap_or(&true);
    if sp_on {
        let mut spcfg = json!({
            "text": feature_text_projects(&lang)
        });
        let sb = format!("{}/{}", hash(SP, 12), hash(&spcfg.to_string(), 8));
        spcfg["__build"] = json!(sb);
        let spcfg_json = spcfg.to_string().replace('<', "\\u003c");
        parts.push("window.__akitFeature = window.__akitFeature || {};".to_string());
        parts.push(format!("window.__akitFeature[\"sidebar-projects\"] = {};", spcfg_json));
        parts.push(format!(
            "try {{\n{}\n}} catch (e) {{ try {{ console.error('[agy-kit] feature sidebar-projects failed:', e && e.message); }} catch (_) {{ }} }}",
            SP
        ));
    }

    let body = parts.join("\n");
    // One function scope: a top-level `const DICT` would throw on the second evaluate in the same
    // document, silently killing every hot update after the first.
    let source = format!("(function(){{\n{}\n}})();", body);

    let v = version_of(&d);
    let version = format!("d{}+{}", v, hash(&body, 9));
    let page_build = format!("{}/d{}/{}", ebuild, v, lang);
    let entries = keys.len();
    let rules = d.get("rules").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
    let prefixes = d.get("prefixes").and_then(|x| x.as_array()).map(|a| a.len()).unwrap_or(0);
    Composed { source, version, page_build, entries, rules, prefixes, language: lang, dict_version: v }
}
