// feature: context-meter (Google Antigravity desktop app)
// Antigravity does not surface a per-turn context-window number the way Cline/Copilot do; what it
// *does* publish, live, is the account's **credit quota** — the meaningful "how much room is left"
// figure for this app. So this meter reads Google's own PlanStatus and shows prompt-credit usage:
//     ▓▓░░░ 12%  🎯 440 left
// (used / total, and remaining). If a per-turn context object ever appears it is used too, but the
// quota is the reliable signal. When neither is found the meter hides — no fabricated numbers.
//
// Data source (verified on App v2.38.0): a React prop `userStatus.planStatus` reachable from the
// fiber tree:
//   { availablePromptCredits, usedPromptCredits, availableFlowCredits, usedFlowCredits,
//     availableFlexCredits, usedFlexCredits, planInfo: { planName, teamsTier, ... } }
// total = used + available; pct = used / total.
//
// Runs inside the webview. Config arrives as window.__akitFeature["context-meter"].
(function () {
  var ID = "context-meter";
  var VER = 2;
  var CFG = (window.__akitFeature && window.__akitFeature[ID]) || {};
  var st = window.__akitFeatureState = window.__akitFeatureState || {};
  var BUILD = String(CFG.__build || "v" + VER);
  if (st[ID + "_build"] === BUILD) return;
  if (st[ID + "_timer"]) clearInterval(st[ID + "_timer"]);
  st[ID + "_build"] = BUILD;
  st[ID] = VER;

  var TEXT = CFG.text || {};
  function t(k, f) { return TEXT[k] || f; }
  var GLYPH = CFG.glyph || "🎯";

  function fiberOf(n) { for (var k in n) if (k.indexOf("__reactFiber$") === 0) return n[k]; return null; }
  function rootFiber() {
    var r = document.getElementById("root"); if (!r) return null;
    for (var k in r) if (k.indexOf("__reactContainer$") === 0) return r[k];
    return r._reactRootContainer ? r._reactRootContainer._internalRoot.current : fiberOf(r);
  }
  function num(v) { var n = Number(v); return isFinite(n) ? n : null; }

  // Walk the fiber tree once per tick to find userStatus.planStatus (stable across renders).
  function readPlan() {
    var f = rootFiber(), g = 0;
    while (f && g < 9000) {
      g++;
      var p = f.memoizedProps;
      if (p && p.userStatus && p.userStatus.planStatus) {
        var ps = p.userStatus.planStatus;
        if (ps.availablePromptCredits != null || ps.usedPromptCredits != null) return ps;
      }
      f = f.child || f.sibling || (function (x) { while (x) { if (x.sibling) return x.sibling; x = x.return; } return null; })(f);
    }
    return null;
  }

  // composer control row = nearest ancestor of the editor that holds >=2 buttons; render into its
  // last child row that holds buttons (the bottom bar).
  function footerBar() {
    var tb = document.querySelector("textarea,[role=textbox],[contenteditable=true]");
    if (!tb) return null;
    var box = tb, found = null;
    for (var i = 0; i < 14 && box; i++) {
      var btns = box.querySelectorAll("button");
      if (btns.length >= 2) {
        found = box;
        var bar = null;
        for (var k = 0; k < box.children.length; k++) if (box.children[k].querySelectorAll("button").length >= 2) bar = box.children[k];
        if (bar) return bar;
      }
      box = box.parentElement;
    }
    return found;
  }

  function pct(a, b) { if (!b) return null; return Math.max(0, Math.min(100, Math.round((a / b) * 100))); }
  function bars(p) { var full = Math.round(p / 20); var s = ""; for (var i = 0; i < 5; i++) s += i < full ? "▓" : "░"; return s; }
  function fmt(n) { return n == null ? "?" : (n >= 1000 ? Math.round(n).toLocaleString("en-US") : String(n)); }

  var host = null, root = null, last = "";
  function build(bar) {
    root = document.createElement("span");
    root.setAttribute("data-akit-feat", ID);
    root.setAttribute("data-akit-ui", ""); // engine must not translate our own readout
    root.setAttribute("title", "");
    root.style.cssText = "display:inline-flex;align-items:center;gap:6px;flex:none;font-size:12px;line-height:1;opacity:.8;padding:0 6px;font-variant-numeric:tabular-nums";
    bar.appendChild(root); host = bar; last = "";
  }
  function destroy() { if (root && root.parentNode) root.parentNode.removeChild(root); root = host = null; last = ""; }

  function render() {
    var ps = readPlan();
    if (!ps) { destroy(); st[ID + "_stats"] = { version: VER, build: BUILD, meter: "no-plan" }; return; }
    var used = num(ps.usedPromptCredits) || 0;
    var avail = num(ps.availablePromptCredits);
    if (avail == null) avail = 0;
    var total = used + avail;
    var bar = footerBar();
    if (!bar) { st[ID + "_stats"] = { version: VER, build: BUILD, meter: "no-footer" }; return; }
    if (!root || !root.isConnected || host !== bar) { destroy(); build(bar); }
    var p = pct(used, total);
    var flowUsed = num(ps.usedFlowCredits) || 0, flowAvail = num(ps.availableFlowCredits) || 0;
    var sig = used + "|" + avail + "|" + flowUsed + "|" + flowAvail;
    if (sig === last) return;
    last = sig;
    // primary: prompt-credit occupancy; trailing: remaining credits
    root.textContent = (p == null ? "🎯 ?" : bars(p) + " " + p + "%") + "  " + GLYPH + " " + fmt(avail) + " " + t("left", "left");
    var plan = (ps.planInfo && ps.planInfo.planName) ? ps.planInfo.planName : "";
    var tip = t("prompt", "Prompt credits") + ": " + fmt(used) + " / " + fmt(total) + (p != null ? " (" + p + "%)" : "") +
      "  ·  " + t("flow", "Flow") + " " + fmt(flowAvail) + " " + t("left", "left") +
      (plan ? "  ·  " + plan : "");
    root.setAttribute("title", tip);
    st[ID + "_stats"] = { version: VER, build: BUILD, meter: (p != null ? used + " / " + total + " = " + p + "%" : used + " / ?"), used: used, avail: avail, total: total, pct: p, flowAvail: flowAvail, plan: plan };
  }

  if (!document.body) return;
  render();
  st[ID + "_timer"] = setInterval(render, 1500);
})();
