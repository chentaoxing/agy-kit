// feature: sidebar-projects (Google Antigravity desktop app)
// Antigravity's App groups conversations by Project, but — like the native Cline behaviour that
// cline-kit's flagship fixes — a project without conversations can drop out of the visible list, and
// a project you registered but never opened is hard to switch into from the sidebar alone.
//
// This feature keeps the sidebar's project list present: it reads the project list from Antigravity's
// own Zustand store (reachable through the React fiber, the same channel cline-kit/copilot-kit use for
// the usage meter), diffs it against the groups already rendered, and appends the missing ones with the
// app's own styling. Clicking a row drives Antigravity's OWN "Select project" control, so the behaviour
// is identical to doing it by hand — nothing is written into the app's storage.
//
// The store slice name is version-dependent, so it is matched defensively (a project/workspace array of
// {name, id|path}) and the whole feature is a no-op until such a list is found. That makes it safe to
// ship alongside the always-on i18n, and `akit doctor` reports its state.
//
// Runs inside the webview. Config arrives as window.__akitFeature["sidebar-projects"].
(function () {
  var ID = "sidebar-projects";
  var VER = 1;
  var CFG = (window.__akitFeature && window.__akitFeature[ID]) || {};
  var st = window.__akitFeatureState = window.__akitFeatureState || {};
  var BUILD = String(CFG.__build || "v" + VER);
  if (st[ID + "_build"] === BUILD) return;
  if (st[ID + "_observer"]) { try { st[ID + "_observer"].disconnect(); } catch (e) { } }
  if (st[ID + "_timer"]) clearInterval(st[ID + "_timer"]);
  st[ID + "_build"] = BUILD;
  st[ID] = VER;

  var TEXT = CFG.text || {};
  function t(k, f) { return TEXT[k] || f; }
  var MAX_ROWS = CFG.maxRows || 80;

  function norm(s) { return String(s == null ? "" : s).replace(/\s+/g, " ").trim(); }
  function base(p) { p = norm(p).replace(/[\\/]+$/, ""); var i = Math.max(p.lastIndexOf("/"), p.lastIndexOf("\\")); return i >= 0 ? p.slice(i + 1) : p; }
  function fiberOf(n) { for (var k in n) if (k.indexOf("__reactFiber$") === 0) return n[k]; return null; }
  function rootFiber() {
    var r = document.getElementById("root");
    if (!r) return null;
    for (var k in r) if (k.indexOf("__reactContainer$") === 0) return r[k];
    return r._reactRootContainer ? r._reactRootContainer._internalRoot.current : fiberOf(r);
  }

  function looksLikeProject(o) {
    if (!o || typeof o !== "object") return false;
    var name = o.name || o.displayName || o.title;
    var id = o.id || o.projectId || o.workspaceId || o.spaceId;
    var path = o.path || o.rootPath || o.folderPath || o.fsPath;
    return !!((name || path) && (id || path));
  }

  // Collect the project array from the store graph. The slice name is version-dependent, so we accept
  // ONLY an array whose owning key clearly names a project/workspace/space collection and whose items
  // look like projects. We deliberately do NOT fall back to any generic {name, path} array: the plugin
  // (14), skill (348) and marketplace (109) registries also match that loose shape, and mistaking them
  // for projects floods the sidebar. No confident match => the feature is a safe no-op.
  var REJECT = /plugin|marketplace|skill|agent|rule|hook|workflow|mcp|command|entry|entries|browse|search/i;
  function projectKey(k) { return /(^|[^a-z])(projects?|workspaces?|spaces?)([^a-z]|$)/i.test(k) && !REJECT.test(k); }
  function collectProjects() {
    var start = rootFiber();
    var pool = [];
    var seen = new Set();
    var f = start, guard = 0;
    function scanObj(label, o, depth) {
      if (!o || typeof o !== "object" || depth > 5 || seen.has(o)) return;
      seen.add(o);
      for (var k in o) {
        if (k === "__proto__") continue;
        var v; try { v = o[k]; } catch (e) { continue; }
        if (Array.isArray(v) && v.length && v.length <= MAX_ROWS && projectKey(k)) {
          var np = v.filter(looksLikeProject).length;
          if (np >= Math.max(1, Math.floor(v.length * 0.8))) {
            if (pool.length < 4) pool.push({ key: label + "." + k, arr: v });
          }
        } else if (v && typeof v === "object" && depth < 5) {
          scanObj(label + "." + k, v, depth + 1);
        }
      }
    }
    while (f && guard < 8000) {
      guard++;
      if (f.memoizedProps && typeof f.memoizedProps === "object") scanObj("p", f.memoizedProps, 0);
      if (f.memoizedState && typeof f.memoizedState === "object") scanObj("s", f.memoizedState, 0);
      if (pool.length >= 2) break;
      f = f.child || f.sibling || (function (x) { while (x) { if (x.sibling) return x.sibling; x = x.return; } return null; })(f);
    }
    var map = {};
    pool.forEach(function (e) {
      e.arr.filter(looksLikeProject).forEach(function (x) {
        var id = x.id || x.projectId || x.workspaceId || x.spaceId || x.path || x.rootPath;
        if (!id) return;
        var label = norm(x.name || x.displayName || x.title || base(x.path || x.rootPath || ""));
        if (!label) return;
        map[String(id)] = { id: id, label: label, path: x.path || x.rootPath || x.folderPath || "" };
      });
    });
    return Object.keys(map).map(function (k) { return map[k]; }).slice(0, MAX_ROWS);
  }

  // the sidebar list container: the scroll region holding conversation/project group headers
  function sidebarBox() {
    var existing = document.querySelector("[data-akit-feat='" + ID + "']");
    if (existing && existing.parentElement) return existing.parentElement;
    var nav = document.querySelector('nav,aside,[class*=sidebar i],[class*=Sidebar]') || document.body;
    // prefer a vertical scroller within the left column that already has group-header buttons
    var lists = nav.querySelectorAll('[class*=overflow-y]');
    var pick = null;
    for (var i = 0; i < lists.length; i++) {
      var r = lists[i].getBoundingClientRect();
      if (r.left < 340 && r.width > 120 && lists[i].querySelectorAll("button").length >= 1) { pick = lists[i]; break; }
    }
    return pick || null;
  }

  // labels of groups Antigravity already renders (so we never duplicate)
  function nativeLabels(box) {
    var out = [];
    if (!box) return out;
    var bs = box.querySelectorAll("button");
    for (var i = 0; i < bs.length; i++) {
      if (bs[i].closest("[data-akit-feat]")) continue;
      var name = norm(bs[i].innerText || bs[i].getAttribute("aria-label"));
      if (name && out.indexOf(name) < 0) out.push(name);
    }
    return out;
  }

  // Drive Antigravity's own project selector rather than mutating its store.
  var switching = false;
  function openProject(label) {
    if (switching) return;
    switching = true;
    var all = [].slice.call(document.querySelectorAll("button"));
    var chip = all.find(function (b) { return /Select project|选择项目/i.test(b.getAttribute("aria-label") || "") || norm(b.innerText) === "No Project" || /Select project/i.test(b.getAttribute("aria-label") || ""); });
    var finish = function () { switching = false; setTimeout(render, 300); setTimeout(render, 1200); };
    if (!chip) { flash(t("errNoChip", "Could not find the project selector")); finish(); return; }
    chip.click();
    setTimeout(function () {
      var row = [].slice.call(document.querySelectorAll("button,[role=option],[role=menuitem]")).find(function (e) { return norm(e.innerText) === norm(label) || norm(e.getAttribute && e.getAttribute("title")) === norm(label); });
      if (row) row.click(); else flash(t("errNotListed", "That project is not in the list"));
      finish();
    }, 500);
  }

  var flashMsg = "";
  function flash(m) { flashMsg = m; render(); setTimeout(function () { flashMsg = ""; render(); }, 2600); }

  function buildRow(proj, isCurrent) {
    var wrap = document.createElement("div");
    wrap.className = "mb-0.5 min-w-0";
    wrap.setAttribute("data-akit-feat", ID);
    var head = document.createElement("button");
    head.type = "button";
    head.className = "flex h-7 w-full min-w-0 items-center gap-1.5 rounded-md px-1 text-left text-xs";
    head.title = proj.path || proj.label;
    var sp = document.createElement("span");
    sp.className = "block min-w-0 truncate";
    sp.textContent = proj.label;
    head.appendChild(sp);
    if (isCurrent) { var cur = document.createElement("span"); cur.className = "ml-auto shrink-0 text-[11px] opacity-70"; cur.textContent = t("current", "current"); head.appendChild(cur); }
    head.addEventListener("click", function () { openProject(proj.label); });
    wrap.appendChild(head);
    if (flashMsg) { var e = document.createElement("div"); e.className = "px-1 text-[11px] opacity-80"; e.textContent = flashMsg; wrap.appendChild(e); }
    return wrap;
  }

  var sig = "";
  function render() {
    var box = sidebarBox();
    if (!box) { clearRows(); st[ID + "_stats"] = { version: VER, build: BUILD, state: "no-sidebar" }; return; }
    var projs = collectProjects();
    if (!projs.length) { clearRows(); st[ID + "_stats"] = { version: VER, build: BUILD, state: "no-projects-in-store" }; return; }
    var have = nativeLabels(box);
    var currentLabel = "";
    var sel = [].slice.call(document.querySelectorAll("button")).map(function (b) { return b.getAttribute("aria-label") || ""; }).find(function (a) { return /current: /.test(a); });
    if (sel) { var m = sel.match(/current:\s*(.+)$/); if (m) currentLabel = norm(m[1]); }
    var missing = projs.filter(function (p) { return have.indexOf(norm(p.label)) < 0; }).slice(0, MAX_ROWS);
    var s = projs.map(function (p) { return p.label; }).join("|") + "::" + missing.length + "::" + currentLabel + "::" + flashMsg;
    if (s === sig) { report(box, missing.length, projs.length); return; }
    sig = s;
    clearRows();
    if (missing.length) {
      var frag = document.createDocumentFragment();
      var hdr = document.createElement("div");
      hdr.className = "px-1 pt-2 pb-0.5 text-[11px] font-medium opacity-60";
      hdr.setAttribute("data-akit-feat", ID);
      hdr.textContent = t("section", "Projects");
      frag.appendChild(hdr);
      for (var j = 0; j < missing.length; j++) frag.appendChild(buildRow(missing[j], norm(missing[j].label) === currentLabel));
      box.appendChild(frag);
    }
    report(box, box.querySelectorAll(":scope > [data-akit-feat]").length, projs.length);
  }

  function report(box, rows, total) {
    st[ID + "_stats"] = { version: VER, build: BUILD, state: "rendered", projects: total, rows: rows };
  }

  function clearRows() {
    var box = document.querySelector("[data-akit-feat='" + ID + "']");
    var scope = box && box.parentElement ? box.parentElement : null;
    if (!scope) return;
    var olds = scope.querySelectorAll(":scope > [data-akit-feat]");
    for (var i = 0; i < olds.length; i++) olds[i].remove();
  }

  var queued = false;
  function schedule() { if (queued) return; queued = true; (window.requestAnimationFrame || setTimeout)(function () { queued = false; render(); }, 16); }

  if (!document.body) return;
  render();
  st[ID + "_observer"] = new MutationObserver(function (muts) {
    for (var i = 0; i < muts.length; i++) {
      var n = muts[i].target && muts[i].target.nodeType === 1 ? muts[i].target : muts[i].target && muts[i].target.parentElement;
      if (n && n.closest && n.closest("[data-akit-feat]")) continue;
    }
    schedule();
  });
  st[ID + "_observer"].observe(document.body, { childList: true, subtree: true });
  st[ID + "_timer"] = setInterval(render, 1800);
})();
