// tools/collect-strings.js — harvest the English UI strings still left in the running Antigravity
// window, to grow a dictionary. Adapted from the cline-kit / copilot-kit tooling for the Electron hub
// origin (https://127.0.0.1:<dynamic>/).
//
//   akit status                         # note the debug port (written to config.json)
//   PORT=<port> node tools/collect-strings.js
//
// Prints a JSON array of original English labels. Pick the real UI chrome labels, translate them, add
// to assets/dictionaries/<locale>.json, bump `version`, open a PR. Do NOT add proper nouns (Antigravity,
// model / provider / plugin names, paths) or dynamic content as translation targets.
//
// Requires Node 20.10+ (global fetch + WebSocket). Reads nothing from disk; talks only to loopback CDP.

const port = process.env.PORT || process.argv[2];
const hostWant = process.env.PAGE_ORIGIN || '127.0.0.1';
if (!port) {
  console.error('usage: PORT=<debug port> node tools/collect-strings.js   (get the port from `akit status`)');
  process.exit(2);
}

function hostOf(url) {
  const i = url.indexOf('://'); if (i < 0) return url;
  return url.slice(i + 3).split('/')[0].split(':')[0];
}

(async () => {
  const r = await fetch(`http://127.0.0.1:${port}/json/list`);
  const targets = await r.json();
  const page = targets.find(t => t.type === 'page' && hostOf(t.url) === hostWant);
  if (!page) { console.error('no eligible ' + hostWant + ' hub page found on port ' + port); process.exit(1); }

  const ws = new WebSocket(page.webSocketDebuggerUrl);
  let id = 0; const pend = new Map();
  const send = (m, p = {}) => new Promise((res, rej) => { const i = ++id; pend.set(i, { res, rej }); ws.send(JSON.stringify({ id: i, method: m, params: p })); });
  ws.addEventListener('message', ev => { const v = JSON.parse(ev.data); if (v.id && pend.has(v.id)) { const { res, rej } = pend.get(v.id); pend.delete(v.id); v.error ? rej(new Error(v.error.message)) : res(v.result); } });
  await new Promise((res, rej) => { ws.addEventListener('open', res); ws.addEventListener('error', rej); });
  await send('Runtime.enable', {});

  const expr = `(function(){
    var seen={}, list=[];
    function add(s){ s=String(s||'').replace(/\\s+/g,' ').trim(); if(!s) return; if(/[A-Za-z]{3}/.test(s) && !/[\\u3400-\\u9fff]/.test(s) && s.length<=120){ if(!seen[s]){seen[s]=1;list.push(s);} } }
    var tw=document.createTreeWalker(document.documentElement, NodeFilter.SHOW_TEXT); var n;
    while((n=tw.nextNode())){ var p=n.parentElement; if(p && !/SCRIPT|STYLE|TEXTAREA|CODE|PRE/.test(p.tagName) && !p.closest('[data-akit-ui],[data-akit-feat]')) add(n.nodeValue); }
    [].forEach.call(document.querySelectorAll('[aria-label],[placeholder],[title]'),function(e){ if(e.closest('[data-akit-ui],[data-akit-feat]'))return; add(e.getAttribute('aria-label')); add(e.getAttribute('placeholder')); add(e.getAttribute('title')); });
    return JSON.stringify(list);
  })()`;

  const out = await send('Runtime.evaluate', { expression: expr, returnByValue: true });
  const arr = JSON.parse(out.result?.value || '[]');
  console.log(JSON.stringify(arr, null, 2));
  console.error(`${arr.length} english strings on ${page.url}`);
  ws.close(); process.exit(0);
})().catch(e => { console.error('ERR', e.message); process.exit(1); });
