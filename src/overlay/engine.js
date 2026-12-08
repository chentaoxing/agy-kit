/* agy-kit overlay engine (browser side).
 * Runs inside the Antigravity hub page (origin https://127.0.0.1:<dynamic>/). Expects a `DICT` const
 * in scope:
 *   { version, language, entries: {en: text}, prefixes: [{from,to}], rules: [{pattern,out}],
 *     keys: [en...], locales: { code: { version, entries:[...aligned to keys], rules, prefixes } },
 *     attributes?: [..] }
 * `locales` is optional; without it this behaves exactly as the single-dictionary engine.
 * No dependencies, no network, no eval of remote code beyond this data.
 *
 * The Antigravity UI is a React + Zustand app (component classes prefixed `agy-`, Tailwind utilities).
 * This engine is DOM-framework-agnostic: it walks text nodes and a fixed attribute set and only ever
 * does whole-string replacement, so model/provider names, code and user content are never mangled.
 */
(function () {
  var VER = (DICT && DICT.version) || 1;
  var BASE = String((DICT && DICT.engineBuild) || "v" + VER);
  var LANG = (DICT && DICT.language) || "none";
  // Guard on the engine build *and* the dictionary version. Engine-only edits must re-run, and so
  // must a locale switch or `akit update`: those change DICT while this file stays byte-identical.
  var BUILD = BASE + "/d" + VER + "/" + LANG;
  if (window.__akitEngineBuild === BUILD) return;
  if (window.__akitObserver) { try { window.__akitObserver.disconnect(); } catch (e) { } }
  if (window.__akitTimer) { clearInterval(window.__akitTimer); }
  window.__akitEngineBuild = BUILD;
  window.__akitEngineVersion = VER;

  // Every bundled locale is compiled once, on demand, and kept in a table. Compiling all up front
  // would build regexes nobody asked for yet; compiling none would make the language row depend on
  // a live process.
  var TABLES = {};
  function tableFor(code) {
    if (TABLES[code]) return TABLES[code];
    var src = null;
    if (code === LANG) {
      src = { entries: DICT.entries || {}, rules: DICT.rules || [], prefixes: DICT.prefixes || [] };
    } else if (DICT.locales && DICT.keys && DICT.locales[code]) {
      var col = DICT.locales[code], entries = {};
      var values = col.entries || [];
      for (var i = 0; i < DICT.keys.length && i < values.length; i++) {
        if (values[i]) entries[DICT.keys[i]] = values[i];
      }
      src = { entries: entries, rules: col.rules || [], prefixes: col.prefixes || [] };
    }
    if (!src) return null;
    var rules = [];
    for (var r = 0; r < src.rules.length; r++) {
      try { rules.push({ re: new RegExp(src.rules[r].pattern), out: src.rules[r].out }); }
      catch (e) { /* one bad rule must not cost the whole locale */ }
    }
    TABLES[code] = { entries: src.entries, prefixes: src.prefixes, rules: rules };
    return TABLES[code];
  }

  var ACTIVE = tableFor(LANG) || { entries: {}, prefixes: [], rules: [] };
  window.__akitLocale = LANG;
  window.__akitLocales = function () {
    var out = [LANG];
    if (DICT.locales) for (var c in DICT.locales) if (Object.prototype.hasOwnProperty.call(DICT.locales, c) && c !== LANG) out.push(c);
    return out;
  };

  /**
   * Switch the interface language inside the page. Returns false when that locale was not shipped.
   */
  window.__akitSetLocale = function (code) {
    var t = tableFor(code);
    if (!t) return false;
    ACTIVE = t;
    window.__akitLocale = code;
    window.__akitEngineBuild = BASE + "/d" + VER + "/" + code;
    scan(document.documentElement);
    return true;
  };

  function expand(str, m) {
    return str.replace(/\$(\d)/g, function (_, n) { return m[+n] === undefined ? "" : m[+n]; });
  }

  function lookup(s) {
    if (!s) return null;
    var hit = ACTIVE.entries[s];
    if (hit) return hit;
    for (var i = 0; i < ACTIVE.rules.length; i++) {
      var m = s.match(ACTIVE.rules[i].re);
      if (m) {
        var r = expand(ACTIVE.rules[i].out, m);
        if (r && r !== s) return r;
      }
    }
    for (var j = 0; j < ACTIVE.prefixes.length; j++) {
      var from = ACTIVE.prefixes[j].from, to = ACTIVE.prefixes[j].to;
      if (s.length > from.length && s.slice(0, from.length) === from) return to + s.slice(from.length);
    }
    return null;
  }

  var ATTRS = (DICT.attributes || ["placeholder", "aria-label", "title"]);
  var SKIP = { SCRIPT: 1, STYLE: 1, TEXTAREA: 1, CODE: 1, PRE: 1, SVG: 1 };
  var CJK = /[\u3400-\u9fff\uf900-\ufaff]/;
  var LATIN = /[A-Za-z]{3}/;

  // Write counter: an overlay that keeps rewriting the same nodes is chasing its own mutations,
  // which shows up as a frozen webview long before it shows up as a visual bug. `akit doctor`
  // samples this twice and fails when an idle page keeps taking writes.
  var STATS = window.__akitStats = { scans: 0, writes: 0, restored: 0 };

  function norm(s) { return String(s || "").replace(/[\u2018\u2019]/g, "'").replace(/[\u201C\u201D]/g, '"').replace(/\s+/g, " ").trim(); }

  // Anything the kit itself injected is off-limits (already in the user's language, or user content).
  var KIT_UI_SELECTOR = "[data-akit-ui], [data-akit-feat]";
  function isKitUI(el) {
    if (!el || el.nodeType !== 1) return false;
    if (el.__akitOwn == null) {
      try { el.__akitOwn = el.closest && el.closest(KIT_UI_SELECTOR) ? 1 : 0; }
      catch (e) { el.__akitOwn = 0; }
    }
    return el.__akitOwn === 1;
  }

  function translateText(node) {
    var raw = node.nodeValue;
    if (!raw || raw.length > 800) return;
    var el = node.parentElement;
    if (el && SKIP[el.tagName]) return;
    if (isKitUI(el)) return;
    var src = raw;
    if (node.__akitOut != null) {
      src = norm(raw) === norm(node.__akitOut) ? node.__akitSrc : raw;  // the app rewrote it: stale
    }
    var key = norm(src);
    if (key.length < 2) return;
    if (node.__akitSrc == null && (CJK.test(key) || !LATIN.test(key))) return;
    var rep = lookup(key);
    var lead = raw.match(/^\s*/)[0];
    var trail = raw.match(/\s*$/)[0];
    if (!rep || rep === src) {
      // Roll back only a node that still carries **our** output.
      if (node.__akitSrc != null) {
        if (norm(raw) === norm(node.__akitOut)) { node.nodeValue = lead + node.__akitSrc + trail; STATS.restored++; }
        node.__akitSrc = null; node.__akitOut = null;
      }
      return;
    }
    node.__akitSrc = src;
    node.__akitOut = rep;
    // Never write an identical value: our own mutation would wake the observer again (frozen webview).
    var next = lead + rep + trail;
    if (next !== raw) { node.nodeValue = next; STATS.writes++; }
  }

  function translateEl(el) {
    if (!el || el.nodeType !== 1 || !el.getAttribute) return;
    if (isKitUI(el)) return;
    var keep = el.__akitAttrSrc || (el.__akitAttrSrc = {});
    for (var i = 0; i < ATTRS.length; i++) {
      var a = ATTRS[i];
      var v = el.getAttribute(a);
      if (!v && keep[a] == null) continue;
      var src = keep[a] != null && norm(v) === norm(keep[a].out) ? keep[a].src : v;
      var rep = lookup(norm(src));
      if (!rep || rep === src) {
        if (keep[a]) {
          if (norm(v) === norm(keep[a].out)) { el.setAttribute(a, keep[a].src); STATS.restored++; }
          delete keep[a];
        }
        continue;
      }
      keep[a] = { src: src, out: rep };
      if (rep !== v) { el.setAttribute(a, rep); STATS.writes++; }
    }
  }

  function scan(root) {
    var el = root && root.nodeType ? root : document.documentElement;
    if (!el) return;
    try {
      STATS.scans++;
      var w = document.createTreeWalker(el, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT, null, false);
      var n;
      while ((n = w.nextNode())) {
        if (n.nodeType === 3) translateText(n);
        else translateEl(n);
      }
    } catch (e) { /* DOM raced away; next pass will catch it */ }
  }

  var queued = false;
  function schedule() {
    if (queued) return;
    queued = true;
    var run = function () { queued = false; scan(document.documentElement); };
    (window.requestAnimationFrame || setTimeout)(run, 16);
  }

  if (!document.documentElement) return;
  scan(document.documentElement);

  window.__akitObserver = new MutationObserver(function (muts) {
    for (var i = 0; i < muts.length; i++) {
      var m = muts[i];
      if (m.type === "characterData") { translateText(m.target); continue; }
      if (m.type === "attributes") { translateEl(m.target); continue; }
      for (var j = 0; j < m.addedNodes.length; j++) scan(m.addedNodes[j]);
    }
    schedule();
  });
  window.__akitObserver.observe(document.documentElement, {
    childList: true, subtree: true, characterData: true,
    attributes: true, attributeFilter: ATTRS
  });

  // safety net for portals/menus mounted outside the observed subtree
  window.__akitTimer = setInterval(function () { scan(document.documentElement); }, 1200);

  try { console.log("[agy-kit] overlay v" + VER + " loaded (" + Object.keys(ACTIVE.entries).length + " entries, " + window.__akitLocales().length + " locales)"); } catch (e) { }
})();
