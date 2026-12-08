// feature: language-picker (Google Antigravity desktop app)
// Antigravity ships an English-only interface with no language setting, so this adds a row to the
// app's own Settings that looks like the rows it sits among, listing the dictionaries that ship with
// the kit plus "English" to opt out.
//
// Clicking does two things, in order. First window.__akitSetLocale(code) — every locale travels in the
// payload, so the whole window changes on the spot, no reload, no dependency on a live process. Then
// it stores one pending intent in localStorage so the choice is persisted: the resident injector
// consumes it within ~4 s and writes `dictionary` into %APPDATA%\agy-kit\config.json, which is
// what makes the language survive a restart. The injector clears the key after consuming it, so
// `akit locales <code>` from the terminal stays authoritative instead of being overwritten by a stale
// click.
//
// Antigravity's settings is a React panel (agy-* / Tailwind classes, shadcn-style switch rows). The
// settings container is found by locating a dialog/panel that either holds >=2 [role=switch] rows or a
// settings heading, and the row is inserted at the very top. On any other view the feature is a no-op.
//
// Runs inside the webview. Config arrives as window.__akitFeature["language-picker"].
(function () {
  var ID = "language-picker";
  var VER = 1;
  var CFG = (window.__akitFeature && window.__akitFeature[ID]) || {};
  var st = window.__akitFeatureState = window.__akitFeatureState || {};
  var BUILD = String(CFG.__build || "v" + VER);
  if (st[ID + "_build"] === BUILD) return;
  if (st[ID + "_observer"]) { try { st[ID + "_observer"].disconnect(); } catch (e) { } }
  if (st[ID + "_timer"]) clearInterval(st[ID + "_timer"]);
  st[ID + "_build"] = BUILD;
  st[ID] = VER;

  // A newer payload build takes over: drop any rows left behind by an older engine before re-rendering.
  var stale = document.querySelectorAll("[data-akit-lang]");
  for (var s0 = 0; s0 < stale.length; s0++) { if (stale[s0].parentNode) { try { stale[s0].parentNode.removeChild(stale[s0]); } catch (e) { } } }

  var TEXT = CFG.text || {};
  var CHOICES = CFG.choices || [];
  var CURRENT = CFG.current || "zh-CN";
  var PENDING = CFG.pendingKey || "agy-kit.language-pending";
  function t(key, fallback) { return (TEXT && TEXT[key]) || fallback; }

  // Antigravity's own settings surface is the sidebar "Settings" button opening a panel. Its rows use
  // shadcn-style tokens (--foreground/--muted-foreground/--ring); reuse the same class vocabulary so
  // the added row matches its neighbours under both themes.
  var ROW_CLS = "flex flex-col gap-2 md:flex-row md:justify-between md:items-center border-b border-border py-4";
  var LEFT_CLS = "flex flex-col gap-1";
  var TITLE_CLS = "text-sm font-medium text-foreground";
  var HINT_CLS = "text-xs text-muted-foreground";
  var GROUP_CLS = "flex shrink-0 flex-wrap items-center gap-2";
  var BTN_CLS = "inline-flex h-8 cursor-pointer items-center justify-center whitespace-nowrap rounded-md border border-border bg-background px-3 text-sm font-medium outline-none focus-visible:ring-2 focus-visible:ring-ring hover:bg-muted/50";
  var ON_CLS = " ring-2 ring-ring text-foreground";
  var OFF_CLS = " text-muted-foreground";

  function el(tag, cls, text) { var n = document.createElement(tag); if (cls) n.className = cls; if (text != null) n.textContent = text; return n; }

  // Only insert inside Antigravity's real Settings. Match either a dialog/panel holding switch rows or
  // one whose text carries the settings nav vocabulary. Otherwise return null so the row never lands
  // over the home view.
  var CATS = /Appearance|General|Model|Account|Advanced|Rules|Skills|Plugins|Voice|Theme|Update|Settings|Preferences|通用|外观|模型|账户|高级|设置/;
  function settingsBox() {
    var existing = document.querySelector("[data-akit-lang]");
    if (existing && existing.parentElement) return existing.parentElement;
    var cands = document.querySelectorAll('[role=dialog],[role=tabpanel],[class*=settings i],[class*=Settings],[class*=modal]');
    var box = null;
    for (var i = 0; i < cands.length; i++) {
      var c = cands[i];
      var switches = c.querySelectorAll('[role=switch]').length;
      if (switches >= 2 || (switches >= 1 && CATS.test(c.innerText || ""))) { box = c; break; }
    }
    if (!box) {
      // no dialog form: some builds render settings as an inline panel; look for a heading + switches
      var heads = document.querySelectorAll('h1,h2,h3,[role=heading]');
      for (var h = 0; h < heads.length; h++) {
        if (/^(Settings|Preferences|General|Appearance|通用|设置)$/i.test((heads[h].textContent || '').trim())) {
          var p = heads[h].closest('[class*=flex],[class*=overflow]') || heads[h].parentElement;
          if (p && p.querySelectorAll('[role=switch]').length >= 1) { box = p; break; }
        }
      }
    }
    if (!box) return null;
    var sw = box.querySelector('[role=switch]');
    if (sw) {
      var cur = sw;
      for (var up = 0; up < 12 && cur && cur !== box; up++) {
        if (cur.querySelectorAll('[role=switch]').length >= 2) return cur;
        cur = cur.parentElement;
      }
    }
    return box.querySelector('[class*="overflow-y"]') || box;
  }

  function pendingCode() { try { return localStorage.getItem(PENDING); } catch (e) { return null; } }

  function choose(code) {
    var applied = false;
    try { applied = !!(window.__akitSetLocale && window.__akitSetLocale(code)); } catch (e) { applied = false; }
    if (applied) CURRENT = code;
    try { localStorage.setItem(PENDING, code); } catch (e) { }
    if (!applied) armStallWatch(code);
    armUnsavedWatch();
    render();
  }

  var unsaved = false, unsavedTimer = null;
  function armUnsavedWatch() {
    unsaved = false;
    if (unsavedTimer) clearTimeout(unsavedTimer);
    unsavedTimer = setTimeout(function () { unsavedTimer = null; unsaved = true; render(); }, 8000);
  }
  var stalled = false, stallTimer = null;
  function armStallWatch(code) {
    stalled = false;
    if (stallTimer) clearTimeout(stallTimer);
    stallTimer = setTimeout(function () { stallTimer = null; if (pendingCode() === code) { stalled = true; render(); } }, 12000);
  }

  function buildRow() {
    var row = el("div", ROW_CLS);
    row.setAttribute("data-akit-lang", String(VER));
    row.setAttribute("data-akit-ui", ""); // the engine must not re-translate our own labels
    var left = el("div", LEFT_CLS);
    var title = el("div", TITLE_CLS, t("title", "Interface language"));
    var hint = el("div", HINT_CLS, "");
    left.appendChild(title); left.appendChild(hint);
    row.appendChild(left);
    var group = el("div", GROUP_CLS);
    group.setAttribute("role", "group");
    group.setAttribute("aria-label", t("title", "Interface language"));
    var buttons = {};
    for (var i = 0; i < CHOICES.length; i++) {
      (function (c) {
        var b = el("button", "", c.native);
        b.type = "button";
        b.setAttribute("data-akit-code", c.code);
        b.setAttribute("title", c.off ? t("offTip", "Show the app's original text") : c.code + " - " + c.strings + " strings v" + c.version);
        b.addEventListener("click", function () { if (c.code !== CURRENT) choose(c.code); });
        group.appendChild(b);
        buttons[c.code] = b;
      })(CHOICES[i]);
    }
    row.appendChild(group);
    return { row: row, hint: hint, buttons: buttons };
  }

  function paint(built) {
    var p = pendingCode();
    var waiting = p && p !== CURRENT;
    var stuck = waiting && stalled;
    var showingUnsaved = !!(p && p === CURRENT) && unsaved;
    built.hint.textContent = stuck ? t("stalled", "Nothing is applying the change - run `akit start`, then click again.")
      : waiting ? t("switching", "Switching...")
      : showingUnsaved ? t("unsaved", "Applied now; it will not persist until the kit's background service is running.")
      : t("hint", "Added by agy-kit. Applies in a few seconds, no restart.");
    built.hint.style.color = stuck ? "var(--destructive, #d13438)" : showingUnsaved ? "var(--warning, #b58900)" : "";
    for (var i = 0; i < CHOICES.length; i++) {
      var c = CHOICES[i], b = built.buttons[c.code];
      if (!b) continue;
      var on = c.code === CURRENT;
      b.className = BTN_CLS + (on ? ON_CLS : OFF_CLS);
      b.setAttribute("aria-pressed", on ? "true" : "false");
    }
  }

  function signature() {
    return CURRENT + "|" + (pendingCode() || "") + "|" + (stalled ? 1 : 0) + "|" + (unsaved ? 1 : 0) + "|" + CHOICES.length;
  }

  var built = null, sig = "";

  function render() {
    var box = settingsBox();
    if (!box) {
      if (built && built.row && built.row.parentNode) { try { built.row.parentNode.removeChild(built.row); } catch (e) { } }
      built = null;
      st[ID + "_stats"] = { version: VER, build: BUILD, row: "no-settings-page", choices: CHOICES.length };
      return;
    }
    var mine = box.querySelector(":scope > [data-akit-lang]");
    if (built && mine !== built.row) built = null; // Antigravity re-rendered under us
    if (!built) {
      built = buildRow();
      if (mine) box.replaceChild(built.row, mine);
      else box.insertBefore(built.row, box.firstElementChild); // top of the settings content
      sig = "";
    }
    var s = signature();
    var p = pendingCode();
    if (!p || p === CURRENT) {
      if (stalled) { stalled = false; s = ""; }
      if (unsaved) { unsaved = false; if (unsavedTimer) { clearTimeout(unsavedTimer); unsavedTimer = null; } s = ""; }
    }
    if (s !== sig) { sig = s; paint(built); }
    st[ID + "_stats"] = { version: VER, build: BUILD, row: "rendered", current: CURRENT, pending: pendingCode(), stalled: stalled, choices: CHOICES.length };
  }

  var queued = false;
  function schedule() { if (queued) return; queued = true; (window.requestAnimationFrame || setTimeout)(function () { queued = false; render(); }, 16); }

  if (!document.body) return;
  render();
  st[ID + "_observer"] = new MutationObserver(function (muts) {
    for (var i = 0; i < muts.length; i++) {
      var n = muts[i].target && muts[i].target.nodeType === 1 ? muts[i].target : muts[i].target && muts[i].target.parentElement;
      if (n && n.closest && n.closest("[data-akit-lang]")) return; // our own click feedback
    }
    schedule();
  });
  st[ID + "_observer"].observe(document.body, { childList: true, subtree: true, characterData: true });
  st[ID + "_timer"] = setInterval(render, 1500);
})();
