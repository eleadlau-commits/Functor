import { EditorState, Annotation } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { load, core, defLines } from "./core.js";
import { newNotepad, redrawAll } from "./notepad.js";
import { newSource } from "./source.js";
import { sectionFolding, foldAll } from "./fold.js";
import { MathField } from "./mathfield.js";
import { SAMPLE } from "./sample.js";
import "./app.css";
import "./paper.css";

const $ = s => document.querySelector(s);
const esc = s => String(s).replace(/[&<>"']/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
const store = {
  get(k, d) {
    try {
      const v = localStorage.getItem("functor-app." + k);
      return v === null ? d : JSON.parse(v);
    } catch {
      return d;
    }
  },
  set(k, v) {
    try {
      localStorage.setItem("functor-app." + k, JSON.stringify(v));
    } catch {}
  },
};

const PANELS = {
  notepad: { name: "Notepad", short: "Notepad", main: true },
  writer: { name: "Writer", short: "Writer", main: true },
  source: { name: "Short source", short: "Source", main: true },
  page: { name: "Page view", short: "Page" },
  problems: { name: "Errors and warnings", short: "Errors" },
  find: { name: "Find", short: "Find" },
  symbols: { name: "Symbol builder", short: "Symbols" },
  std: { name: "Compiled source", short: "Compiled" },
};
const OLD_KIND = { search: "find", spelling: "find", stdedit: "std" };

const ICON = {
  fold: '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="m4 10 4-4 4 4"/></svg>',
  unfold: '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="m4 6 4 4 4-4"/></svg>',
  close: '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="m4.5 4.5 7 7M11.5 4.5l-7 7"/></svg>',
  grip: '<svg viewBox="0 0 16 16" aria-hidden="true" class="fill"><circle cx="6" cy="4" r="1.1"/><circle cx="10" cy="4" r="1.1"/><circle cx="6" cy="8" r="1.1"/><circle cx="10" cy="8" r="1.1"/><circle cx="6" cy="12" r="1.1"/><circle cx="10" cy="12" r="1.1"/></svg>',
};

const KEYS = [
  ["Ctrl+K", "Open the Keep box"],
  ["Ctrl+N", "New tab"],
  ["Ctrl+O", "Open a file"],
  ["Ctrl+S", "Save"],
  ["Ctrl+Shift+S", "Save as"],
  ["Ctrl+W", "Close the tab"],
  ["Ctrl+F", "Search this file"],
  ["Ctrl+P", "Print"],
  ["Ctrl+M", "New inline maths"],
  ["Ctrl+Shift+M", "New display maths"],
  ["$", "Start inline maths in the Notepad"],
  ["Space (in maths)", "Finish the unit before the caret and add its boxes"],
  ["(", "Open a box"],
  [")", "Leave the box"],
  ["Shift+Backspace (in maths)", "Unbox: take the boxes away from the unit before the caret"],
  ["Ctrl+Z (in maths)", "Undo the last step in the formula"],
  ["Enter or Esc (in maths)", "Leave the formula"],
  ["Ctrl+B / Ctrl+I", "Bold / italic"],
];

function loadLayout() {
  const l = store.get("layout", null);
  const fix = k => OLD_KIND[k] || k;
  if (l && Array.isArray(l.cols)) {
    for (const c of l.cols) for (const r of c.rows) r.panel = fix(r.panel);
    return l;
  }
  const old = store.get("panes", null);
  if (Array.isArray(old) && old.length) return { cols: old.map(p => ({ w: p.w || 1, rows: [{ panel: fix(p.panel), h: 1 }] })) };
  return { cols: [{ w: 3, rows: [{ panel: "notepad", h: 1 }] }, { w: 2, rows: [{ panel: "page", h: 1 }] }] };
}

const app = {
  tabs: [],
  cur: null,
  layout: loadLayout(),
  settings: store.get("settings", { theme: "auto", lang: "en-GB", size: 17 }),
  bars: store.get("bars", {}),
  views: {},
  paper: null,
  search: { q: "", hits: [], at: -1 },
};

const sync = Annotation.define();
let tabSeq = 0;

function newTab(name = "Untitled", text = "", handle = null) {
  const t = { id: ++tabSeq, name, text, saved: text, handle, np: null, src: null };
  app.tabs.push(t);
  switchTab(t.id);
  saveSession();
  return t;
}

const EDITORS = ["notepad", "writer", "source"];

function mainView() {
  return app.views.notepad || app.views.writer || app.views.source;
}

function tab() {
  return app.tabs.find(t => t.id === app.cur);
}

function switchTab(id) {
  const old = tab();
  if (old) {
    old.st = old.st || {};
    for (const k of EDITORS) if (app.views[k]) old.st[k] = app.views[k].state;
  }
  app.cur = id;
  const t = tab();
  for (const k of EDITORS) {
    const v = app.views[k];
    if (!v) continue;
    const st = t.st && t.st[k];
    if (st && st.doc.toString() === t.text) v.setState(st);
    else v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: t.text }, annotations: sync.of(true) });
  }
  renderTabs();
  compileSoon(0);
  saveSession();
}

function closeTab(id) {
  const t = app.tabs.find(x => x.id === id);
  if (!t) return;
  if (t.text !== t.saved && !confirmBox(`“${t.name}” has changes that are not saved. Close it anyway?`)) return;
  const i = app.tabs.indexOf(t);
  app.tabs.splice(i, 1);
  if (!app.tabs.length) newTab();
  else if (app.cur === id) switchTab(app.tabs[Math.max(0, i - 1)].id);
  renderTabs();
  saveSession();
}

function confirmBox(msg) {
  try {
    return window.confirm(msg);
  } catch {
    return true;
  }
}

function saveSession() {
  store.set(
    "tabs",
    app.tabs.map(t => ({ name: t.name, text: t.text, saved: t.saved }))
  );
  store.set("cur", app.tabs.findIndex(t => t.id === app.cur));
}

function edited(from, u) {
  const t = tab();
  if (!t) return;
  t.text = u.state.doc.toString();
  if (!u.transactions.some(tr => tr.annotation(sync))) {
    for (const k of EDITORS) if (k !== from && app.views[k]) app.views[k].dispatch({ changes: u.changes, annotations: sync.of(true) });
  }
  renderTabs();
  compileSoon();
  clearTimeout(edited.t);
  edited.t = setTimeout(saveSession, 400);
}

let compileTimer;
function compileSoon(ms = 160) {
  clearTimeout(compileTimer);
  compileTimer = setTimeout(compileNow, ms);
}

function compileNow() {
  const t = tab();
  if (!t || !core.ready()) return;
  const t0 = performance.now();
  app.paper = core.compile(t.text);
  app.paper.ms = performance.now() - t0;
  renderStatus();
  for (const k of shown()) refreshPanel(k);
  if (app.search.q) runSearch(app.search.q, false);
}

function renderTabs() {
  const el = $("#tabs");
  el.innerHTML = app.tabs
    .map(
      t => `<div class="tab${t.id === app.cur ? " on" : ""}" data-id="${t.id}" role="tab" aria-selected="${t.id === app.cur}"><button class="tab-name" data-id="${t.id}">${esc(t.name)}${t.text !== t.saved ? '<span class="dot" aria-label="not saved">•</span>' : ""}</button><button class="tab-x" data-x="${t.id}" aria-label="Close ${esc(t.name)}">×</button></div>`
    )
    .join("");
}

function renderStatus() {
  const p = app.paper;
  const t = tab();
  const words = t ? (t.text.replace(/\$[^$]*\$/g, " ").match(/[A-Za-z]+/g) || []).length : 0;
  $("#st-left").textContent = t ? `${t.name}${t.text !== t.saved ? " · not saved" : ""} · ${words} words${p ? ` · ${p.ms.toFixed(1)} ms` : ""}` : "";
  const e = p ? p.errors : 0;
  const w = p ? p.warnings : 0;
  $("#st-right").innerHTML = `<button id="st-counts" class="${e ? "bad" : w ? "warn" : "ok"}" aria-label="Show errors and warnings"><span class="e">✕ ${e}</span> <span class="w">⚠ ${w}</span></button>`;
}

function shown() {
  return app.layout.cols.flatMap(c => c.rows.map(r => r.panel));
}

function where(k) {
  for (const [ci, c] of app.layout.cols.entries()) for (const [ri, r] of c.rows.entries()) if (r.panel === k) return [ci, ri];
  return null;
}

function tidyLayout() {
  const seen = new Set();
  for (const c of app.layout.cols) c.rows = c.rows.filter(r => PANELS[r.panel] && !seen.has(r.panel) && seen.add(r.panel)).slice(0, 2);
  app.layout.cols = app.layout.cols.filter(c => c.rows.length).slice(0, 3);
  if (!shown().some(k => PANELS[k].main)) {
    if (!app.layout.cols.length) app.layout.cols.push({ w: 3, rows: [] });
    app.layout.cols[0].rows.unshift({ panel: "notepad", h: 1 });
    app.layout.cols[0].rows = app.layout.cols[0].rows.slice(0, 2);
  }
}

function paneHtml(k, closable) {
  return `<div class="pane-tag" data-k="${k}" title="Drag to move ${PANELS[k].name}"><span class="grip">${ICON.grip}</span>${PANELS[k].short}${closable ? `<button class="icon ghost" data-close-pane="${k}" aria-label="Close ${PANELS[k].name}" title="Close">${ICON.close}</button>` : ""}</div><div class="pane-body" id="pb-${k}"></div>`;
}

function colTemplate() {
  const cs = app.layout.cols;
  return cs.map((c, i) => `minmax(0,${c.w}fr)${i < cs.length - 1 ? " 6px" : ""}`).join(" ");
}

function rowTemplate(c) {
  return c.rows.map((r, i) => `minmax(0,${r.h}fr)${i < c.rows.length - 1 ? " 6px" : ""}`).join(" ");
}

function renderPanes() {
  tidyLayout();
  const main = $("#panes");
  const before = {};
  for (const sec of main.querySelectorAll(".pane")) before[sec.dataset.k] = sec.getBoundingClientRect();
  for (const k in app.views) {
    const v = app.views[k];
    const t = tab();
    if (t && EDITORS.includes(k)) (t.st = t.st || {})[k] = v.state;
    v.destroy();
  }
  app.views = {};
  main.innerHTML = "";
  main.style.gridTemplateColumns = colTemplate();
  const closable = shown().length > 1;
  app.layout.cols.forEach((c, ci) => {
    const col = document.createElement("div");
    col.className = "col";
    col.dataset.c = ci;
    col.style.gridTemplateRows = rowTemplate(c);
    c.rows.forEach((r, ri) => {
      const k = r.panel;
      const sec = document.createElement("section");
      sec.className = "pane" + (PANELS[k].main ? " main" : " side");
      sec.dataset.k = k;
      sec.dataset.c = ci;
      sec.dataset.r = ri;
      sec.setAttribute("aria-label", PANELS[k].name);
      sec.innerHTML = paneHtml(k, closable);
      col.append(sec);
      if (ri < c.rows.length - 1) {
        const h = document.createElement("div");
        h.className = "hsplit";
        h.dataset.c = ci;
        h.setAttribute("role", "separator");
        col.append(h);
      }
    });
    main.append(col);
    if (ci < app.layout.cols.length - 1) {
      const s = document.createElement("div");
      s.className = "split";
      s.dataset.i = ci;
      s.setAttribute("role", "separator");
      main.append(s);
    }
  });
  for (const sec of main.querySelectorAll(".pane")) mountPanel(sec.dataset.k, sec.querySelector(".pane-body"));
  store.set("layout", app.layout);
  renderVList();
  if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
    for (const sec of main.querySelectorAll(".pane")) {
      const o = before[sec.dataset.k];
      const n = sec.getBoundingClientRect();
      if (o) {
        if (Math.abs(o.left - n.left) < 1 && Math.abs(o.top - n.top) < 1 && Math.abs(o.width - n.width) < 1 && Math.abs(o.height - n.height) < 1) continue;
        sec.animate(
          [{ transformOrigin: "0 0", transform: `translate(${o.left - n.left}px,${o.top - n.top}px) scale(${o.width / n.width},${o.height / n.height})`, opacity: 0.7 }, { transformOrigin: "0 0", transform: "none", opacity: 1 }],
          { duration: 240, easing: "cubic-bezier(.2,.8,.2,1)" }
        );
      } else sec.animate([{ opacity: 0, transform: "scale(.96)" }, { opacity: 1, transform: "none" }], { duration: 220, easing: "cubic-bezier(.2,.8,.2,1)" });
    }
  }
}

function closePanel(k) {
  const w = where(k);
  if (!w || shown().length < 2) return;
  app.layout.cols[w[0]].rows.splice(w[1], 1);
  renderPanes();
}

function placePanel(k, z) {
  if (z.kind === "swap") {
    const t = where(z.ref);
    if (!t || z.ref === k) return;
    const f = where(k);
    if (f) app.layout.cols[f[0]].rows[f[1]].panel = z.ref;
    app.layout.cols[t[0]].rows[t[1]].panel = k;
    return renderPanes();
  }
  const f = where(k);
  if (f) {
    if (z.kind === "split" && z.ref === k) return;
    app.layout.cols[f[0]].rows.splice(f[1], 1);
    app.layout.cols = app.layout.cols.filter(c => c.rows.length);
  }
  const t = where(z.ref);
  if (!t) {
    app.layout.cols.push({ w: 2, rows: [{ panel: k, h: 1 }] });
    return renderPanes();
  }
  if (z.kind === "split") {
    const c = app.layout.cols[t[0]];
    c.rows.splice(z.pos === "top" ? 0 : c.rows.length, 0, { panel: k, h: 1 });
  } else if (z.kind === "newcol") {
    if (app.layout.cols.length >= 3) return renderPanes();
    app.layout.cols.splice(z.side === "before" ? t[0] : t[0] + 1, 0, { w: 2, rows: [{ panel: k, h: 1 }] });
  }
  renderPanes();
}

function renderVList() {
  const on = new Set(shown());
  $("#vlist").innerHTML = Object.entries(PANELS)
    .map(([k, v]) => `<button class="vchip${on.has(k) ? " on" : ""}${v.main ? " is-main" : ""}" data-vchip="${k}" title="${v.name}: ${on.has(k) ? "drag to move, click to hide" : "drag into place, or click to add"}">${v.short}</button>${k === "source" ? '<span class="vsep"></span>' : ""}`)
    .join("");
}

function mountPanel(kind, el) {
  const t = tab();
  if (EDITORS.includes(kind)) {
    const make = kind === "source" ? newSource : (p, d, f) => newNotepad(p, d, f, kind === "notepad");
    app.views[kind] = make(el, t.text, u => edited(kind, u));
    const st = t.st && t.st[kind];
    if (st && st.doc.toString() === t.text) app.views[kind].setState(st);
  } else if (kind === "symbols") mountSymbols(el);
  else if (kind === "std") mountStd(el);
  else if (kind === "find") mountFind(el);
  refreshPanel(kind);
}

function refreshPanel(kind) {
  const el = document.getElementById("pb-" + kind);
  if (!el || !app.paper) return;
  if (kind === "page") {
    paginate(el, app.paper.html || '<p class="hint">The page is empty. Type in the Notepad.</p>');
  } else if (kind === "problems") {
    const d = app.paper.diags;
    el.innerHTML = d.length
      ? `<ul class="probs">${d
          .map(x => `<li><button class="${x.error ? "e" : "w"}" data-line="${x.line}"><span class="ln">${x.line ? "line " + x.line : "file"}</span> ${x.error ? "Error" : "Warning"}: ${esc(x.text)}</button></li>`)
          .join("")}</ul>`
      : `<p class="hint">No errors or warnings.</p>`;
  } else if (kind === "std") {
    refreshStd();
  } else if (kind === "find") {
    refreshFind();
  } else if (kind === "symbols") {
    refreshPalette();
  }
}

function det(key, title, body, open = true, extra = "") {
  const o = app.bars["open-" + key];
  return `<details class="sec" data-sec="${key}"${(o === undefined ? open : o) ? " open" : ""}><summary>${title}${extra}</summary><div class="sec-body">${body}</div></details>`;
}

function mountStd(el) {
  el.innerHTML = `<div class="stdp">${det("mine", "This file", '<div id="std-mine"></div>')}${det(
    "stdlines",
    "Standard package",
    '<div class="stdbar"><span class="hint">Loaded before every file. A change counts for all your files on this computer.</span><span id="std-state" class="chip-note"></span><button class="chip" data-tool="std-reset" title="Go back to the standard package that comes with Functor">Reset</button></div><div id="std-diags"></div><div class="stde-ed"></div>'
  )}${det("long", "Long source", '<div id="std-long"></div>', false)}</div>`;
  const v = newSource(el.querySelector(".stde-ed"), core.std(), () => {
    clearTimeout(mountStd.t);
    mountStd.t = setTimeout(applyStd, 350);
  }, sectionFolding, "Standard package");
  app.views.stdlines = v;
  foldAll(v);
  $("#std-state").textContent = store.get("std", null) ? "Changed" : "As shipped";
}

function refreshStd() {
  const box = document.getElementById("std-mine");
  if (!box) return;
  const t = tab();
  const mine = defLines(t.text).split("\n").filter(Boolean);
  box.innerHTML = mine.length
    ? `<ul class="deflist">${mine.map(l => `<li><code>${esc(l)}</code></li>`).join("")}</ul>`
    : '<p class="hint">This file has no sym or type lines. Make one in the Symbol builder, or type one anywhere, for example <code>sym ?a.q = ?a.attach(top,dot)</code>.</p>';
  const lb = document.getElementById("std-long");
  if (lb && lb.closest("details").open) {
    core.setDefs(defLines(t.text));
    const ms = mathsOf(t.text).slice(0, 300);
    lb.innerHTML = ms.length ? `<table class="longt"><tr><th>Line</th><th>Short</th><th>Long</th></tr>${ms.map(m => `<tr><td><button data-line="${m.line}">${m.line}</button></td><td><code>${esc(m.src)}</code></td><td><code>${esc(core.long(m.src))}</code></td></tr>`).join("")}</table>` : '<p class="hint">No maths yet.</p>';
  }
}

function mathsOf(text) {
  const out = [];
  let block = null;
  text.split("\n").forEach((l, i) => {
    const t = l.trim();
    if (block) {
      if (t.startsWith("$$")) block = null;
      else if (t) out.push({ line: i + 1, src: t });
      return;
    }
    if (t.startsWith("$$")) {
      const m = t.slice(2).match(/^(.*?)\$\$/);
      if (m) out.push({ line: i + 1, src: m[1].trim() });
      else block = true;
      return;
    }
    if (/^(sym|type) /.test(t)) return;
    const re = /(?<!\\)\$([^$]+)\$/g;
    let m;
    while ((m = re.exec(l))) out.push({ line: i + 1, src: m[1].trim() });
  });
  return out;
}

function applyStd(text = app.views.stdlines ? app.views.stdlines.state.doc.toString() : null, quiet = false) {
  if (text === null) return;
  const same = text === core.stdDefault();
  const diags = core.setStd(same ? "" : text);
  store.set("std", same ? null : text);
  const st = document.getElementById("std-state");
  if (st) st.textContent = same ? "As shipped" : "Changed";
  const box = document.getElementById("std-diags");
  if (box) box.innerHTML = diags.length ? `<ul class="probs">${diags.map(d => `<li><span class="e">Line ${d.line}: ${esc(d.text)}</span></li>`).join("")}</ul>` : "";
  if (quiet) return;
  redrawAll([app.views.notepad, app.views.writer]);
  compileNow();
}

function myStdLines() {
  const mine = store.get("std", null);
  if (!mine) return [];
  const base = new Set(core.stdDefault().split("\n").map(l => l.trim()));
  return mine.split("\n").map(l => l.trim()).filter(l => /^(sym|type) /.test(l) && !base.has(l));
}

function mountFind(el) {
  el.innerHTML = `<div class="findp">${det("search", "Search", `<input id="sp-q" type="search" placeholder="Search this file" aria-label="Search this file" value="${esc(app.search.q)}"><div id="sp-hits"></div>`)}${det("outline", "Contents", '<div id="find-outline"></div>')}${det("spell", "Spelling", '<div id="find-spell"></div>', false)}</div>`;
}

function refreshFind() {
  const o = document.getElementById("find-outline");
  if (!o) return;
  renderHits(document.getElementById("sp-hits"));
  const ol = app.paper.outline;
  o.innerHTML = ol.length ? `<ul class="outline">${ol.map(h => `<li style="padding-left:${(h.level - 1) * 14}px"><button data-line="${h.line}">${esc(h.text)}</button></li>`).join("")}</ul>` : '<p class="hint">No headings yet.</p>';
  const sp = document.getElementById("find-spell");
  if (sp && sp.closest("details").open) runSpelling(sp);
}

const PAGE = { w: 794, h: 1123, pad: 94 };

function paginate(el, html, cls = (app.paper && app.paper.classes) || "") {
  const top = el.scrollTop;
  el.innerHTML = `<div class="here" hidden></div><div class="pages"><div class="page measure fn-paper ${cls}">${html}</div></div>`;
  const wrap = el.querySelector(".pages");
  const m = wrap.firstChild;
  const room = PAGE.h - 2 * PAGE.pad;
  const kids = [...m.children];
  const pages = [[]];
  let used = 0;
  for (const k of kids) {
    if (k.classList.contains("fn-pagebreak")) {
      if (pages[pages.length - 1].length) pages.push([]);
      used = 0;
      continue;
    }
    const r = k.getBoundingClientRect();
    const cs = getComputedStyle(k);
    const h = r.height + parseFloat(cs.marginTop) + parseFloat(cs.marginBottom);
    const prev = pages[pages.length - 1];
    if (used + h > room && prev.length) {
      const last = prev[prev.length - 1];
      if (last && /^H[2-6]$/.test(last.tagName) && prev.length > 1) {
        prev.pop();
        pages.push([last]);
        used = last.getBoundingClientRect().height;
      } else {
        pages.push([]);
        used = 0;
      }
    }
    pages[pages.length - 1].push(k);
    used += h;
  }
  wrap.innerHTML = "";
  pages.forEach((list, i) => {
    const pg = document.createElement("div");
    pg.className = "page fn-paper " + cls;
    for (const k of list) pg.append(k);
    const n = document.createElement("div");
    n.className = "page-no";
    n.textContent = i + 1;
    pg.append(n);
    wrap.append(pg);
  });
  stackNotes(wrap);
  fitPages(el);
  el.scrollTop = top;
  if (el.id === "pb-page") {
    el.onscroll = () => here(el);
    here(el);
  }
}

function here(el) {
  const bar = el.querySelector(".here");
  if (!bar) return;
  const top = el.getBoundingClientRect().top + 44;
  const hs = [...el.querySelectorAll(".page :is(h2,h3,h4,h5,h6)")];
  const chain = [];
  for (const h of hs) {
    if (h.getBoundingClientRect().top > top) break;
    const lv = +h.tagName[1];
    while (chain.length && +chain[chain.length - 1].tagName[1] >= lv) chain.pop();
    chain.push(h);
  }
  bar.hidden = !chain.length;
  bar.innerHTML = chain.map((h, i) => `<button data-here="${hs.indexOf(h)}" title="${esc(h.textContent.trim())}">${esc(h.textContent.trim())}</button>`).join('<span class="sep">›</span>');
}

function stackNotes(wrap) {
  for (const pg of wrap.querySelectorAll(".page")) {
    let low = -Infinity;
    for (const n of pg.querySelectorAll(".fn-side")) {
      const r = n.getBoundingClientRect();
      if (r.top < low + 6) {
        const dy = low + 6 - r.top;
        n.style.transform = `translateY(${dy}px)`;
        low = r.bottom + dy;
      } else low = r.bottom;
    }
  }
}

function fitPages(el) {
  const wrap = el.querySelector(".pages");
  if (!wrap) return;
  const k = Math.min(1, (el.clientWidth - 32) / PAGE.w);
  wrap.style.setProperty("--zoom", k.toFixed(3));
}

new ResizeObserver(() => {
  const el = document.getElementById("pb-page");
  if (el) fitPages(el);
}).observe(document.body);

function jumpLine(line, sel) {
  const v = mainView();
  if (!v || !line) return;
  const l = v.state.doc.line(Math.min(line, v.state.doc.lines));
  const range = sel ? { anchor: l.from + sel[0], head: l.from + sel[1] } : { anchor: l.from };
  v.dispatch({ selection: range, effects: EditorView.scrollIntoView(range.anchor, { y: "center" }) });
  v.focus();
  for (const k of EDITORS) if (app.views[k] && app.views[k] !== v) app.views[k].dispatch({ selection: range, effects: EditorView.scrollIntoView(range.anchor, { y: "center" }) });
}

function insertText(s) {
  const v = mainView();
  if (!v) return;
  const { from, to } = v.state.selection.main;
  v.dispatch({ changes: { from, to, insert: s }, selection: { anchor: from + s.length } });
  v.focus();
}

let symField = null;
const UNIT_PARTS = [
  ["letter", "Letter", "How the base letter is drawn. Pick one.", [["blackboard", ".alphabet(bb)"], ["fraktur", ".alphabet(frak)"], ["script", ".alphabet(script)"], ["bold", ".alphabet(bold)"], ["upright", ".alphabet(up)"]]],
  ["shape", "Shape", "Change the glyph itself.", [["turn 90°", ".deform(turn,90)"], ["flip", ".deform(flip,x)"], ["wide", ".deform(wide,2)"], ["slant", ".deform(slant,15)"], ["half", ".clip(right,50)"], ["filled", ".fill"]]],
  ["parts", "Parts", "Put a box next to it. Type into the box after you add it.", [["power", ".attach(sup,())"], ["index", ".attach(sub,())"], ["above", ".attach(over,())"], ["below", ".attach(under,())"], ["hat", ".attach(top,hat)"], ["circle", ".attach(around,circle,fit)"], ["brackets", ".p"]]],
  ["role", "Role", "How it is spaced in a formula. Pick one, or none for a plain symbol.", [["relation", ".role(rel)"], ["operator", ".role(bin)"], ["large", ".role(large)"]]],
];
const ONE_OF = { letter: "alphabet", role: "role" };

function splitChain(src) {
  let depth = 0, start = -1;
  for (let i = 0; i < src.length; i++) {
    const c = src[i];
    if (c === "(") depth++;
    else if (c === ")") depth--;
    else if (c === "." && depth === 0 && /[A-Za-z]/.test(src[i + 1] || "")) {
      start = i;
      break;
    }
  }
  if (start < 0) return { base: src, ops: [] };
  const rest = src.slice(start);
  const out = [];
  depth = 0;
  let from = 0;
  for (let i = 1; i <= rest.length; i++) {
    const c = rest[i];
    if (c === "(") depth++;
    else if (c === ")") depth--;
    if (i === rest.length || (c === "." && depth === 0 && /[A-Za-z]/.test(rest[i + 1] || ""))) {
      out.push(rest.slice(from, i));
      from = i;
    }
  }
  return { base: src.slice(0, start), ops: out };
}

function mountSymbols(el) {
  const parts = UNIT_PARTS.map(([id, g, help, xs]) => `<div class="ugroup" data-group="${id}"><div class="uhead"><b>${g}</b><span>${help}</span></div><div class="ubtns">${xs.map(([n, t]) => `<button class="ubtn" data-unit="${esc(t)}" title="${esc(t)}" aria-pressed="false">${esc(n)}</button>`).join("")}</div></div>`).join("");
  el.innerHTML = `<div class="symp">${det(
    "sb-find",
    "Find",
    `<input id="sym-q" class="field" type="search" placeholder="Find a symbol, for example arrow or hat" aria-label="Find a symbol"><p class="hint">Click a result to put it in the text at the caret.</p><div id="sym-pal" class="pal"></div>`
  )}${det(
    "sb-build",
    "Build",
    `<div class="symcard"><div id="sym-field" class="sym-field" tabindex="-1"></div><div id="sym-chain" class="chain" aria-label="The parts of the unit"></div></div><div class="units">${parts}</div><div class="row"><button id="sym-insert" class="primary" title="Put the unit in the text at the caret">Insert</button><button id="sym-to-def" title="Give this unit a short name">Save as a name…</button><button id="sym-clear" class="ghost" title="Go back to a plain x">Start again</button></div><div id="sym-long" class="mono"></div>`
  )}${det(
    "sb-def",
    "Save as a name",
    `<form id="def-form" class="defform" onsubmit="return false"><div class="kinds" role="radiogroup" aria-label="Kind of name"><label class="kind"><input type="radio" name="kind" value="sym" checked><b>Symbol</b><span>A short name for a longer source.</span></label><label class="kind"><input type="radio" name="kind" value="type"><b>Group</b><span>A name for a list of members.</span></label></div><label><span id="def-left-l">Name</span><input name="left" autocomplete="off" spellcheck="false"></label><label><span id="def-right-l">Stands for</span><input name="right" autocomplete="off" spellcheck="false"></label><label><span>Meaning</span><input name="meaning" placeholder="optional, read aloud by screen readers" autocomplete="off"></label></form><div class="defout"><pre id="def-line" class="mono"></pre><div id="def-check"></div></div><div class="row"><button id="def-add" class="primary" disabled>Add to the file</button></div>`,
    false
  )}</div>`;
  const host = el.querySelector("#sym-field");
  const start = src => {
    symField = new MathField(host, {
      src,
      display: true,
      defs: defLines(tab().text),
      onChange: (text, s) => {
        el.querySelector("#sym-long").textContent = s.pure_long ? "Long source: " + s.pure_long : "";
        el.dataset.src = text;
        store.set("symbol", text);
        renderChain(el);
      },
      onExit: () => {},
    });
    renderChain(el);
  };
  host.addEventListener("pointerdown", e => {
    if (host.classList.contains("mf")) return;
    e.preventDefault();
    start(el.dataset.src || "");
  });
  el.dataset.src = store.get("symbol", "x.hat");
  drawSym(el);
  symStart = start;
  const f = el.querySelector("#def-form");
  f.addEventListener("input", checkDef);
  f.addEventListener("change", checkDef);
  checkDef();
}

function renderChain(el) {
  const c = el.querySelector("#sym-chain");
  if (!c) return;
  const { base, ops } = splitChain(el.dataset.src || "");
  const name = t => UNIT_PARTS.flatMap(g => g[3]).find(x => x[1] === t)?.[0];
  c.innerHTML = `<span class="cbase" title="The base">${esc(base.trim() || "empty")}</span>${ops.map((o, i) => `<span class="cop" title="${esc(name(o) || "")}"><code>${esc(o)}</code><button class="icon" data-rmop="${i}" aria-label="Remove ${esc(o)}" title="Remove">${ICON.close}</button></span>`).join("")}`;
  const on = new Set(ops);
  el.querySelectorAll("[data-unit]").forEach(b => b.setAttribute("aria-pressed", on.has(b.dataset.unit) ? "true" : "false"));
}

function setSym(src) {
  const el = document.getElementById("pb-symbols");
  if (!el) return;
  el.dataset.src = src;
  store.set("symbol", src);
  if (symField && document.querySelector("#sym-field.mf")) symStart(src);
  else drawSym(el);
}

function drawSym(el) {
  core.setDefs(defLines(tab().text));
  const host = el.querySelector("#sym-field");
  const d = core.draw(el.dataset.src || "", true);
  host.innerHTML = `<div class="mf-draw">${d.svg}</div><div class="hint">${d.errors.length ? esc(d.errors.join(" ")) : "Click to type the base"}</div>`;
  el.querySelector("#sym-long").textContent = el.dataset.src ? "Long source: " + core.long(el.dataset.src) : "";
  renderChain(el);
}

function addUnitPart(t) {
  const el = document.getElementById("pb-symbols");
  if (!el) return;
  let { base, ops } = splitChain((el.dataset.src || "").trimEnd());
  if (!base.trim()) base = "x";
  if (ops.includes(t)) return setSym(base + ops.filter(o => o !== t).join(""));
  const group = UNIT_PARTS.find(g => g[3].some(x => x[1] === t))?.[0];
  if (ONE_OF[group]) ops = ops.filter(o => !o.startsWith("." + ONE_OF[group] + "("));
  if (/[ +\-=,;]/.test(base.trim()) && !/^\(.*\)$/.test(base.trim())) base = `(${base.trim()})`;
  const glyphOp = /^\.(alphabet|deform|clip|fill|join)\b/.test(t);
  const at = glyphOp ? ops.findIndex(o => !/^\.(alphabet|deform|clip|fill|join)\b/.test(o)) : -1;
  if (at >= 0) ops.splice(at, 0, t);
  else ops.push(t);
  setSym(base + ops.join(""));
}

function removeUnitPart(i) {
  const el = document.getElementById("pb-symbols");
  if (!el) return;
  const { base, ops } = splitChain(el.dataset.src || "");
  ops.splice(i, 1);
  setSym(base + ops.join(""));
}

function defLine() {
  const f = document.getElementById("def-form");
  if (!f) return null;
  const v = Object.fromEntries(new FormData(f));
  const left = (v.left || "").trim();
  const right = (v.right || "").trim();
  if (!left || !right) return null;
  const m = (v.meaning || "").trim().replace(/"/g, "'");
  return { kind: v.kind, left, right, line: `${v.kind} ${left}${m ? ` "${m}"` : ""} = ${right}` };
}

function checkDef() {
  const f = document.getElementById("def-form");
  if (!f) return;
  const type = f.kind.value === "type";
  $("#def-left-l").textContent = type ? "Group name" : "Name";
  $("#def-right-l").textContent = type ? "Members" : "Stands for";
  f.left.placeholder = type ? "for example vec" : "csum, or ?a.q to take an input";
  f.right.placeholder = type ? "for example u, v, w" : "for example ?a.attach(top,dot)";
  const d = defLine();
  const out = $("#def-check");
  const add = $("#def-add");
  $("#def-line").textContent = d ? d.line : "";
  if (!d) {
    out.innerHTML = `<p class="hint">${type ? "Other names can then match any member with ?a:NAME." : "Write ?a where the name takes an input. The check runs as you type."}</p>`;
    add.disabled = true;
    return;
  }
  const file = defLines(tab().text);
  const errs = core.checkDef(d.line).map(x => ({ e: true, t: x.text }));
  const warn = [];
  if (!type && !/^\?/.test(d.left) && /\?/.test(d.left) === false && /[^A-Za-z0-9]/.test(d.left)) warn.push("A short form with signs and no hole is rare. Check that this is what you want.");
  if (/\?[a-z]+/.test(d.right) && !/\?/.test(d.left)) errs.push({ e: true, t: "The right side has a hole that the left side does not have." });
  const holesL = new Set(d.left.match(/\?[a-z]+/g) || []);
  for (const h of d.right.match(/\?[a-z]+/g) || []) if (!holesL.has(h)) errs.push({ e: true, t: `The hole ${h} is not on the left side.` });
  const fileLefts = file.split("\n").map(l => l.match(/^(?:sym|type) (\S+)/)).filter(Boolean).map(m => m[1]);
  const stdLefts = core.words().defs.map(x => x.form);
  if (fileLefts.includes(d.left)) warn.push(`This file already defines ${d.left}. The new line replaces it.`);
  else if (stdLefts.includes(d.left)) warn.push(`The std already has ${d.left}. Your line will replace the std line in this file.`);
  let preview = "";
  if (!errs.length) {
    core.setDefs(file + "\n" + d.line);
    const ex = type ? d.right.split(",")[0].trim() : d.left.replace(/\?([a-z]+)(:[a-z]+)?/g, (_, n) => ({ a: "x", b: "y", c: "z", n: "2", x: "t" })[n] || "u");
    const r = core.draw(ex, true);
    for (const e of r.errors) errs.push({ e: true, t: `Drawing ${ex}: ${e}` });
    if (!r.errors.length) preview = `<div class="defprev"><span class="hint">${esc(ex)} draws as</span> <span class="mf-draw">${r.svg}</span></div>`;
    core.setDefs(file);
  }
  out.innerHTML =
    (errs.length || warn.length
      ? `<ul class="probs">${errs.map(x => `<li><span class="e">Error: ${esc(x.t)}</span></li>`).join("")}${warn.map(x => `<li><span class="w">Note: ${esc(x)}</span></li>`).join("")}</ul>`
      : '<p class="hint ok">No problems found.</p>') + preview;
  add.disabled = errs.length > 0;
}

function addDefToFile() {
  const d = defLine();
  const v = mainView();
  if (!d || !v) return;
  const text = v.state.doc.toString();
  let at = 0;
  const fm = text.match(/^---\n[\s\S]*?\n---\n/);
  if (fm) at = fm[0].length;
  const lines = text.slice(at).split("\n");
  let k = 0;
  while (k < lines.length && (lines[k].trim() === "" || /^(sym|type|let) /.test(lines[k].trim()))) k++;
  let pos = at + lines.slice(0, k).join("\n").length;
  while (pos > at && text[pos - 1] === "\n" && text[pos - 2] === "\n") pos--;
  const insert = (pos > at && text[pos - 1] !== "\n" ? "\n" : "") + d.line + "\n";
  v.dispatch({ changes: { from: pos, insert } });
  alertBox("Added to the file: " + d.line);
}

let symStart = null;
function symSrc() {
  const el = document.getElementById("pb-symbols");
  return el ? el.dataset.src || "" : "";
}

let palQ = "";
function refreshPalette() {
  const el = document.getElementById("sym-pal");
  if (!el) return;
  const w = core.words();
  const q = palQ.toLowerCase();
  const defs = w.defs.filter(d => !q || d.form.toLowerCase().includes(q) || (d.meaning || "").toLowerCase().includes(q));
  const glyphs = w.glyphs.filter(g => !q || g.toLowerCase().includes(q));
  const mine = defLines(tab().text).split("\n").filter(Boolean).map(l => l.match(/^(?:sym|type) (\S+)/)?.[1]).filter(Boolean);
  core.setDefs(defLines(tab().text));
  const form = d => `<button class="form" data-ins="${esc(d.form.replace(/\?[a-z]+(:[a-z]+)?/g, "()"))}" title="${esc(d.meaning || "")}"><code>${esc(d.form)}</code>${d.meaning ? `<span>${esc(d.meaning)}</span>` : ""}</button>`;
  const glyph = g => {
    const d = core.draw(g, false);
    return `<button class="g" data-ins="${esc(g)}" title="${esc(g)}">${d.errors.length ? esc(g) : d.svg}<span>${esc(g)}</span></button>`;
  };
  el.innerHTML =
    (mine.length ? det("pal-mine", `In this file <i>${mine.length}</i>`, `<div class="forms">${mine.map(m => form({ form: m })).join("")}</div>`) : "") +
    det("pal-forms", `From the std <i>${defs.length}</i>`, `<div class="forms">${defs.slice(0, 200).map(form).join("")}</div>`, !!q) +
    det("pal-glyphs", `Glyphs <i>${glyphs.length}</i>`, `<div class="glyphs">${(q || app.bars["open-pal-glyphs"] ? glyphs.slice(0, 240) : []).map(glyph).join("")}</div>`, !!q);
}

let spell = null;
async function runSpelling(el) {
  el.innerHTML = `<p class="hint">Loading the dictionary…</p>`;
  if (!spell) {
    const [{ default: nspell }, aff, dic] = await Promise.all([import("nspell"), import("../node_modules/dictionary-en/index.aff?raw"), import("../node_modules/dictionary-en/index.dic?raw")]);
    spell = nspell(aff.default, dic.default);
  }
  const t = tab();
  const lines = t.text.split("\n");
  const bad = [];
  let display = false;
  lines.forEach((l, i) => {
    const tt = l.trim();
    if (tt.startsWith("$$")) {
      if (!/^\$\$.*\$\$/.test(tt)) display = !display;
      return;
    }
    if (display || /^(sym|type|let|:::|\[)/.test(tt)) return;
    const plain = l.replace(/\$[^$]*\$/g, m => " ".repeat(m.length)).replace(/`[^`]*`/g, m => " ".repeat(m.length)).replace(/@[\w:.\-]+/g, m => " ".repeat(m.length)).replace(/\{[^}]*\}/g, m => " ".repeat(m.length));
    const re = /[A-Za-z][A-Za-z']*/g;
    let m;
    while ((m = re.exec(plain))) {
      const w = m[0].replace(/'$/, "");
      if (w.length > 1 && !spell.correct(w)) bad.push({ w, line: i + 1, at: m.index });
    }
  });
  el.innerHTML = bad.length
    ? `<ul class="probs">${bad
        .slice(0, 300)
        .map(b => `<li><button class="w" data-line="${b.line}" data-at="${b.at}" data-len="${b.w.length}"><span class="ln">line ${b.line}</span> <b>${esc(b.w)}</b> ${esc(spell.suggest(b.w).slice(0, 3).join(", "))}</button></li>`)
        .join("")}</ul>`
    : `<p class="hint">No spelling problems found.</p>`;
}

function runSearch(q, jump = true) {
  app.search.q = q;
  const t = tab();
  const hits = [];
  if (q) {
    const lq = q.toLowerCase();
    t.text.split("\n").forEach((l, i) => {
      let k = l.toLowerCase().indexOf(lq);
      while (k >= 0) {
        hits.push({ line: i + 1, at: k, text: l });
        k = l.toLowerCase().indexOf(lq, k + Math.max(1, lq.length));
      }
    });
  }
  app.search.hits = hits;
  if (app.search.at >= hits.length) app.search.at = hits.length - 1;
  if (jump && hits.length && app.search.at < 0) app.search.at = 0;
  renderHits($("#qs-list"));
  renderHits(document.getElementById("sp-hits"));
  $("#qs-count").textContent = q ? (hits.length ? `${app.search.at + 1} of ${hits.length}` : "No match") : "";
}

function renderHits(el) {
  if (!el) return;
  const { hits, q, at } = app.search;
  if (!q) {
    el.innerHTML = "";
    return;
  }
  el.innerHTML = hits.length
    ? hits
        .slice(0, 200)
        .map((h, i) => {
          const a = Math.max(0, h.at - 40);
          const pre = (a > 0 ? "…" : "") + h.text.slice(a, h.at);
          const hit = h.text.slice(h.at, h.at + q.length);
          const post = h.text.slice(h.at + q.length, h.at + q.length + 60);
          return `<button class="hit${i === at ? " on" : ""}" data-hit="${i}"><span class="ln">line ${h.line}</span><span class="ctx">${esc(pre)}<mark>${esc(hit)}</mark>${esc(post)}</span></button>`;
        })
        .join("")
    : `<p class="hint">No match for “${esc(q)}”.</p>`;
}

function step(d) {
  const n = app.search.hits.length;
  if (!n) return;
  app.search.at = (app.search.at + d + n) % n;
  goHit();
}

function goHit() {
  const h = app.search.hits[app.search.at];
  if (!h) return;
  renderHits($("#qs-list"));
  renderHits(document.getElementById("sp-hits"));
  $("#qs-count").textContent = `${app.search.at + 1} of ${app.search.hits.length}`;
  const v = app.views.source || mainView();
  const l = v.state.doc.line(h.line);
  const r = { anchor: l.from + h.at, head: l.from + h.at + app.search.q.length };
  for (const k of EDITORS) {
    const x = app.views[k];
    if (x) x.dispatch({ selection: r, effects: EditorView.scrollIntoView(r.anchor, { y: "center" }) });
  }
  const sel = $("#qs-list .hit.on");
  if (sel) sel.scrollIntoView({ block: "nearest" });
}

function alertBox(msg) {
  const t = $("#toast");
  t.textContent = msg;
  t.hidden = false;
  clearTimeout(alertBox.t);
  alertBox.t = setTimeout(() => (t.hidden = true), 3500);
}

function openDialog(id) {
  for (const d of document.querySelectorAll(".dlg")) d.hidden = d.id !== id;
  $("#scrim").hidden = false;
  const f = document.querySelector(`#${id} input, #${id} button, #${id} select`);
  if (f) f.focus();
}

function openRef(at = "") {
  const f = $("#ref-frame");
  if (!f.getAttribute("src")) f.setAttribute("src", "reference.html" + at);
  else if (at && f.contentWindow) f.contentWindow.location.hash = at;
  openDialog("dlg-ref");
}

function closeDialogs() {
  for (const d of document.querySelectorAll(".dlg")) d.hidden = true;
  $("#scrim").hidden = true;
  $("#fmenu").hidden = true;
  $("#xmenu").hidden = true;
}

const KEEP = [
  ["New tab", () => newTab()],
  ["Open file", () => openFile()],
  ["Save", () => save()],
  ["Save as", () => save(true)],
  ["Settings", () => openDialog("dlg-settings")],
  ["Dark mode", () => setTheme(document.documentElement.dataset.theme === "dark" ? "light" : "dark")],
  ["Language: English (UK)", () => setLang("en-GB")],
  ["Language: English (US)", () => setLang("en-US")],
  ["View: arrange the panels", () => toggleView(true)],
  ["Export options", () => openDialog("dlg-export")],
  ["Print", () => printPage()],
  ["Keyboard keys", () => openDialog("dlg-help")],
  ["Reference", () => openRef()],
  ["Glossary", () => openRef("#glossary")],
  ["Edit the standard package", () => ensurePanel("std")],
  ["Find: search, spelling and contents", () => ensurePanel("find")],
  ["Symbol builder", () => ensurePanel("symbols")],
  ["Load the sample file", () => newTab("Sample.fn", SAMPLE)],
];

function renderKeep(q = "") {
  const lq = q.toLowerCase();
  const items = KEEP.map((k, i) => [k, i]).filter(([k]) => k[0].toLowerCase().includes(lq));
  $("#keep-list").innerHTML = items.map(([k, i], n) => `<li><button data-keep="${i}" class="${n === 0 ? "on" : ""}">${esc(k[0])}</button></li>`).join("");
}

function setTheme(v) {
  app.settings.theme = v;
  if (v === "auto") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = v;
  store.set("settings", app.settings);
  const s = $("#set-theme");
  if (s) s.value = v;
}

function setLang(v) {
  app.settings.lang = v;
  document.documentElement.lang = v;
  store.set("settings", app.settings);
  const s = $("#set-lang");
  if (s) s.value = v;
  if (shown().includes("find")) refreshPanel("find");
}

function setSize(v) {
  app.settings.size = v;
  document.documentElement.style.setProperty("--doc-size", v + "px");
  store.set("settings", app.settings);
}

function toggleView(on = !document.body.classList.contains("viewing")) {
  document.body.classList.toggle("viewing", on);
  $("#vlist").hidden = !on;
  $("#vflip").hidden = !on;
  $("#view").setAttribute("aria-pressed", String(on));
  if (on) {
    renderVList();
    flashZones();
  }
}

async function openFile() {
  if (window.showOpenFilePicker) {
    try {
      const [h] = await window.showOpenFilePicker({ types: [{ description: "Functor files", accept: { "text/plain": [".fn", ".md", ".txt"] } }] });
      const f = await h.getFile();
      newTab(f.name, await f.text(), h);
      return;
    } catch (e) {
      if (e && e.name === "AbortError") return;
    }
  }
  $("#file-in").click();
}

async function save(as = false) {
  const t = tab();
  if (!t) return;
  if (!as && t.handle && t.handle.createWritable) {
    try {
      const w = await t.handle.createWritable();
      await w.write(t.text);
      await w.close();
      t.saved = t.text;
      renderTabs();
      renderStatus();
      saveSession();
      alertBox(`Saved ${t.name}.`);
      return;
    } catch {}
  }
  if (window.showSaveFilePicker) {
    try {
      const h = await window.showSaveFilePicker({ suggestedName: t.name.endsWith(".fn") ? t.name : t.name + ".fn" });
      const w = await h.createWritable();
      await w.write(t.text);
      await w.close();
      t.handle = h;
      t.name = h.name;
      t.saved = t.text;
      renderTabs();
      renderStatus();
      saveSession();
      alertBox(`Saved ${t.name}.`);
      return;
    } catch (e) {
      if (e && e.name === "AbortError") return;
    }
  }
  download(t.name.endsWith(".fn") ? t.name : t.name + ".fn", t.text, "text/plain");
  t.saved = t.text;
  renderTabs();
  saveSession();
}

function download(name, text, type) {
  try {
    const a = document.createElement("a");
    a.href = URL.createObjectURL(new Blob([text], { type }));
    a.download = name;
    document.body.append(a);
    a.click();
    a.remove();
    alertBox(`Saved ${name} to your downloads.`);
  } catch {
    copyOut(text);
  }
}

async function copyOut(text) {
  try {
    await navigator.clipboard.writeText(text);
    alertBox("This window cannot download files. The text is on your clipboard.");
  } catch {
    alertBox("This window cannot download or copy files.");
  }
}

function pageHtml(opts = {}) {
  const css = [...document.querySelectorAll("style")].map(s => s.textContent).join("\n");
  const t = tab();
  return `<!DOCTYPE html><html lang="${app.settings.lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>${esc(app.paper.title || t.name)}</title><style>${css}
@page{size:${opts.size || "A4"};margin:${opts.margin || "2.5cm"}}body{background:#fff;color:#111}</style></head><body class="export"><article class="sheet fn-paper ${app.paper.classes || ""}">${app.paper.html}</article></body></html>`;
}

function printPage() {
  let root = document.getElementById("print-root");
  if (!root) {
    root = document.createElement("div");
    root.id = "print-root";
    document.body.append(root);
  }
  root.style.width = PAGE.w + 40 + "px";
  paginate(root, app.paper ? app.paper.html : "");
  root.querySelector(".pages").style.setProperty("--zoom", "1");
  document.body.classList.add("printing");
  const title = document.title;
  const t = tab();
  document.title = (app.paper && app.paper.title) || (t ? t.name.replace(/\.fn$/, "") : "Functor");
  setTimeout(() => (document.title = title), 1000);
  try {
    window.print();
  } catch {
    alertBox("This window cannot print. Use the desktop app, or export the page as HTML and print it from your browser.");
  }
  setTimeout(() => document.body.classList.remove("printing"), 500);
}

function withMyStd(text) {
  const lines = myStdLines();
  if (!lines.length) return text;
  const fm = text.match(/^---\n[\s\S]*?\n---\n/);
  const at = fm ? fm[0].length : 0;
  return text.slice(0, at) + lines.join("\n") + "\n" + (text.slice(at).startsWith("\n") ? "" : "\n") + text.slice(at);
}

function doExport(kind, opts = {}) {
  const t = tab();
  const base = (t.name || "Untitled").replace(/\.fn$/, "");
  if (kind === "fn") download(base + ".fn", opts.mystd ? withMyStd(t.text) : t.text, "text/plain");
  else if (kind === "html") download(base + ".html", pageHtml(opts), "text/html");
  else if (kind === "print") printPage();
}

function bind() {
  const dismiss = e => {
    const t = e.target;
    if (!(t instanceof Element)) return;
    if (!t.closest("#fmenu, #logo")) $("#fmenu").hidden = true;
    if (!t.closest("#xmenu, #export")) $("#xmenu").hidden = true;
    if (!t.closest("#qs")) $("#qs-pop").hidden = true;
  };
  document.addEventListener("pointerdown", dismiss, true);
  document.addEventListener("focusin", dismiss, true);
  document.addEventListener("click", e => {
    const el = e.target.closest("button, [data-line]");
    if (!el) return;
    if (el.dataset.x) return closeTab(+el.dataset.x);
    if (el.classList.contains("tab-name")) return switchTab(+el.dataset.id);
    if (el.dataset.keep !== undefined) {
      closeDialogs();
      $("#qs-pop").hidden = true;
      $("#qs-in").value = "";
      return KEEP[+el.dataset.keep][1]();
    }
    if (el.dataset.closePane !== undefined) return closePanel(el.dataset.closePane);
    if (el.dataset.vchip) {
      if (vchipDragged) return;
      const k = el.dataset.vchip;
      if (shown().includes(k)) {
        if (PANELS[k].main && shown().filter(x => PANELS[x].main).length < 2) return alertBox("Keep at least one main panel: the Notepad, the Writer or the short source.");
        return closePanel(k);
      }
      return ensurePanel(k);
    }
    if (el.dataset.unit) return addUnitPart(el.dataset.unit);
    if (el.dataset.rmop !== undefined) return removeUnitPart(+el.dataset.rmop);
    if (el.id === "sym-to-def") {
      const d = document.querySelector('[data-sec="sb-def"]');
      if (d) d.open = true;
      const f = document.getElementById("def-form");
      if (f) {
        f.right.value = symSrc();
        if (!f.left.value) f.left.focus();
        checkDef();
      }
      return;
    }
    if (el.id === "def-add") return addDefToFile();
    if (el.id === "pdf") return printPage();
    if (el.dataset.tool === "std-reset") {
      const d = core.stdDefault();
      const sv = app.views.stdlines;
      if (sv) {
        sv.dispatch({ changes: { from: 0, to: sv.state.doc.length, insert: d } });
        foldAll(sv);
      }
      return applyStd(d);
    }
    if (el.dataset.here !== undefined) {
      const h = document.querySelectorAll("#pb-page .page :is(h2,h3,h4,h5,h6)")[+el.dataset.here];
      const sc = document.getElementById("pb-page");
      if (h && sc) sc.scrollBy({ top: h.getBoundingClientRect().top - sc.getBoundingClientRect().top - 40, behavior: "smooth" });
      return;
    }
    if (el.dataset.hit !== undefined) {
      app.search.at = +el.dataset.hit;
      return goHit();
    }
    if (el.dataset.ins !== undefined) return insertText(`$${el.dataset.ins}$`);
    if (el.id === "sym-insert") {
      const s = symSrc();
      if (s.trim()) insertText(`$${s}$`);
      return;
    }
    if (el.id === "sym-clear") return setSym("x");
    if (el.dataset.line !== undefined && (el.tagName === "BUTTON" || el.closest(".page"))) {
      const at = el.dataset.at;
      return jumpLine(+el.dataset.line, at !== undefined ? [+at, +at + +el.dataset.len] : null);
    }
    const id = el.id;
    if (id === "logo") {
      $("#fmenu").hidden = !$("#fmenu").hidden;
      $("#xmenu").hidden = true;
    } else if (id === "export") {
      $("#xmenu").hidden = !$("#xmenu").hidden;
      $("#fmenu").hidden = true;
    } else if (id === "plus") newTab();
    else if (id === "open") openFile();
    else if (id === "view") toggleView();
    else if (id === "vflip") {
      app.layout.cols.reverse();
      renderPanes();
    }
    else if (id === "st-counts") ensurePanel("problems");
    else if (el.dataset.m) {
      $("#fmenu").hidden = true;
      $("#xmenu").hidden = true;
      const m = el.dataset.m;
      if (m === "new") newTab();
      if (m === "open") openFile();
      if (m === "save") save();
      if (m === "saveas") save(true);
      if (m === "settings") openDialog("dlg-settings");
      if (m === "help") openDialog("dlg-help");
      if (m === "reference") openRef();
      if (m === "glossary") openRef("#glossary");
      if (m === "x-fn") doExport("fn");
      if (m === "x-html") doExport("html");
      if (m === "x-opts") openDialog("dlg-export");
      if (m === "print") doExport("print");
    } else if (el.classList.contains("dlg-close")) closeDialogs();
    else if (id === "x-go") {
      const f = new FormData($("#x-form"));
      closeDialogs();
      doExport(f.get("fmt"), { size: f.get("size"), margin: f.get("margin"), mystd: f.get("mystd") === "1" });
    }
  });
  $("#scrim").addEventListener("click", closeDialogs);
  document.addEventListener("change", e => {
    const s = e.target;
    if (s.id === "set-theme") setTheme(s.value);
    if (s.id === "set-lang") setLang(s.value);
    if (s.id === "set-size") setSize(+s.value);
  });
  $("#file-in").addEventListener("change", async e => {
    const f = e.target.files[0];
    if (f) newTab(f.name, await f.text());
    e.target.value = "";
  });
  const qs = $("#qs-in");
  qs.addEventListener("input", () => {
    app.search.at = -1;
    runSearch(qs.value);
    $("#qs-pop").hidden = !qs.value;
    if (app.search.hits.length) goHit();
  });
  qs.addEventListener("focus", () => ($("#qs-pop").hidden = !qs.value));
  qs.addEventListener("keydown", e => {
    if (e.key === "Enter" || e.key === "ArrowDown") {
      e.preventDefault();
      step(e.shiftKey ? -1 : 1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      step(-1);
    } else if (e.key === "Escape") {
      $("#qs-pop").hidden = true;
      mainView()?.focus();
    }
  });
  $("#qs-up").addEventListener("click", () => step(-1));
  $("#qs-down").addEventListener("click", () => step(1));
  document.addEventListener("input", e => {
    if (e.target.id === "sp-q") {
      app.search.at = -1;
      qs.value = e.target.value;
      runSearch(e.target.value);
    }
    if (e.target.id === "sym-q") {
      palQ = e.target.value;
      refreshPalette();
    }
    if (e.target.id === "keep-q") renderKeep(e.target.value);
  });
  document.addEventListener(
    "toggle",
    e => {
      const d = e.target;
      if (!(d instanceof HTMLDetailsElement) || !d.dataset.sec) return;
      app.bars["open-" + d.dataset.sec] = d.open;
      store.set("bars", app.bars);
      if (!d.open) return;
      if (d.dataset.sec === "pal-glyphs" && !d.querySelector(".g")) refreshPalette();
      if (d.dataset.sec === "spell") runSpelling(document.getElementById("find-spell"));
      if (d.dataset.sec === "long") refreshStd();
      if (d.dataset.sec === "stdlines" && app.views.stdlines) app.views.stdlines.requestMeasure();
    },
    true
  );
  $("#keep-q").addEventListener("keydown", e => {
    const items = [...document.querySelectorAll("#keep-list button")];
    let i = items.findIndex(b => b.classList.contains("on"));
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (items[i]) items[i].classList.remove("on");
      i = (i + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length;
      items[i]?.classList.add("on");
    } else if (e.key === "Enter" && items[i]) {
      e.preventDefault();
      items[i].click();
    }
  });

  document.addEventListener("keydown", e => {
    const mod = e.ctrlKey || e.metaKey;
    const k = e.key.toLowerCase();
    if (e.key === "Escape") closeDialogs();
    if (!mod) return;
    if (k === "k") {
      e.preventDefault();
      $("#keep-q").value = "";
      renderKeep();
      openDialog("dlg-keep");
    } else if (k === "s") {
      e.preventDefault();
      save(e.shiftKey);
    } else if (k === "o") {
      e.preventDefault();
      openFile();
    } else if (k === "n" && !e.shiftKey) {
      e.preventDefault();
      newTab();
    } else if (k === "w") {
      e.preventDefault();
      closeTab(app.cur);
    } else if (k === "f") {
      e.preventDefault();
      qs.focus();
      qs.select();
    } else if (k === "p") {
      e.preventDefault();
      printPage();
    }
  });
  bindLayout();
}

let vchipDragged = false;

function flashZones() {
  const zs = zonesNow(null);
  const layer = zoneLayer();
  layer.innerHTML = zs.filter(z => z.show).map(zoneHtml).join("");
  layer.hidden = false;
  layer.classList.remove("fade");
  clearTimeout(flashZones.t);
  flashZones.t = setTimeout(() => {
    layer.classList.add("fade");
    setTimeout(() => {
      if (layer.classList.contains("fade")) layer.hidden = true;
    }, 400);
  }, 900);
}

function zoneHtml(z) {
  const [l, t, w, h] = z.show;
  return `<div class="zone${z.kind === "newcol" ? " edge" : ""}" style="left:${l + 4}px;top:${t + 4}px;width:${w - 8}px;height:${h - 8}px"><span>${z.label}</span></div>`;
}

function zoneLayer() {
  let l = document.getElementById("zones");
  if (!l) {
    l = document.createElement("div");
    l.id = "zones";
    l.hidden = true;
    document.body.append(l);
  }
  return l;
}

function zonesNow(k) {
  const out = [];
  const cols = [...document.querySelectorAll("#panes > .col")];
  const n = cols.length;
  cols.forEach((col, ci) => {
    const R = col.getBoundingClientRect();
    const rows = app.layout.cols[ci].rows;
    const top = rows[0].panel;
    if (rows.length === 1) {
      const h = R.height;
      const self = top === k;
      if (!self) {
        out.push({ kind: "split", ref: top, pos: "top", box: [R.left, R.top, R.width, h / 2], show: [R.left + 34, R.top, R.width - 68, h / 2], hit: [R.left + 28, R.top, R.width - 56, h * 0.4], label: "Top" });
        out.push({ kind: "swap", ref: top, box: [R.left, R.top, R.width, h], hit: [R.left + 28, R.top + h * 0.4, R.width - 56, h * 0.2], label: "Swap with " + PANELS[top].name });
        out.push({ kind: "split", ref: top, pos: "bottom", box: [R.left, R.top + h / 2, R.width, h / 2], show: [R.left + 34, R.top + h / 2, R.width - 68, h / 2], hit: [R.left + 28, R.top + h * 0.6, R.width - 56, h * 0.4], label: "Bottom" });
      }
    } else {
      for (const sec of col.querySelectorAll(".pane")) {
        const r = sec.getBoundingClientRect();
        const p = sec.dataset.k;
        if (p === k) continue;
        out.push({ kind: "swap", ref: p, box: [r.left, r.top, r.width, r.height], show: [r.left + 34, r.top, r.width - 68, r.height], hit: [r.left + 28, r.top, r.width - 56, r.height], label: (k && where(k) ? "Swap with " : "Replace ") + PANELS[p].name });
      }
    }
    if (n < 3) {
      const third = Math.min(R.width / 2, 260);
      if (ci === 0) out.push({ kind: "newcol", ref: top, side: "before", box: [R.left, R.top, third, R.height], show: [R.left, R.top, 34, R.height], hit: [R.left, R.top, 28, R.height], label: "+" });
      out.push({ kind: "newcol", ref: top, side: "after", box: [R.right - third, R.top, third, R.height], show: [R.right - 34, R.top, 34, R.height], hit: [R.right - 28, R.top, 34, R.height], label: "+" });
    }
  });
  return out;
}

function bindLayout() {
  const panes = $("#panes");
  let size = null;
  panes.addEventListener("pointerdown", e => {
    const s = e.target.closest(".split, .hsplit");
    if (!s) return;
    const a = s.previousElementSibling.getBoundingClientRect();
    const b = s.nextElementSibling.getBoundingClientRect();
    if (s.classList.contains("split")) {
      const i = +s.dataset.i;
      const cs = app.layout.cols;
      size = { col: true, i, p: e.clientX, a: a.width, b: b.width, sum: cs[i].w + cs[i + 1].w };
    } else {
      const c = app.layout.cols[+s.dataset.c];
      size = { col: false, c: +s.dataset.c, p: e.clientY, a: a.height, b: b.height, sum: c.rows[0].h + c.rows[1].h };
    }
    s.setPointerCapture(e.pointerId);
  });
  panes.addEventListener("pointermove", e => {
    if (!size) return;
    const d = (size.col ? e.clientX : e.clientY) - size.p;
    const a = Math.max(140, size.a + d);
    const b = Math.max(140, size.b - d);
    if (size.col) {
      const cs = app.layout.cols;
      cs[size.i].w = (size.sum * a) / (a + b);
      cs[size.i + 1].w = (size.sum * b) / (a + b);
      panes.style.gridTemplateColumns = colTemplate();
    } else {
      const c = app.layout.cols[size.c];
      c.rows[0].h = (size.sum * a) / (a + b);
      c.rows[1].h = (size.sum * b) / (a + b);
      panes.querySelector(`.col[data-c="${size.c}"]`).style.gridTemplateRows = rowTemplate(c);
    }
  });
  panes.addEventListener("pointerup", () => {
    if (size) store.set("layout", app.layout);
    size = null;
  });
  let mv = null;
  const snap = document.createElement("div");
  snap.id = "snap";
  snap.hidden = true;
  document.body.append(snap);
  const ghost = document.createElement("div");
  ghost.id = "ghost";
  ghost.hidden = true;
  document.body.append(ghost);
  const inside = (b, x, y) => x >= b[0] && x <= b[0] + b[2] && y >= b[1] && y <= b[1] + b[3];
  document.addEventListener("pointerdown", e => {
    if (e.button !== 0) return;
    const h = e.target.closest(".pane-tag");
    const chip = e.target.closest("[data-vchip]");
    if (chip) mv = { k: chip.dataset.vchip, chip, x: e.clientX, y: e.clientY, on: false, zone: null, id: e.pointerId };
    else if (h && !e.target.closest("button, select, input")) mv = { k: h.dataset.k, x: e.clientX, y: e.clientY, on: false, zone: null, id: e.pointerId };
    vchipDragged = false;
  });
  document.addEventListener("pointermove", e => {
    if (!mv || e.pointerId !== mv.id) return;
    if (!mv.on) {
      if (Math.hypot(e.clientX - mv.x, e.clientY - mv.y) < 6) return;
      mv.on = true;
      vchipDragged = !!mv.chip;
      mv.zones = zonesNow(mv.k);
      document.body.classList.add("moving");
      document.querySelector(`.pane[data-k="${mv.k}"]`)?.classList.add("lifted");
      ghost.innerHTML = `<b>${PANELS[mv.k].name}</b><span>${PANELS[mv.k].main ? "Main panel" : "Side panel"}</span>`;
      ghost.hidden = false;
      const layer = zoneLayer();
      clearTimeout(flashZones.t);
      layer.classList.remove("fade");
      layer.innerHTML = mv.zones.filter(z => z.show).map(zoneHtml).join("");
      layer.hidden = false;
    }
    e.preventDefault();
    ghost.style.transform = `translate(${e.clientX - 70}px,${e.clientY - 40}px)`;
    const z = mv.zones.find(z => inside(z.hit, e.clientX, e.clientY)) || null;
    const overBar = !z && document.body.classList.contains("viewing") && !mv.chip && e.target.closest && document.elementFromPoint(e.clientX, e.clientY)?.closest("#topbar");
    mv.zone = z;
    mv.remove = !!overBar;
    ghost.classList.toggle("remove", !!overBar);
    if (!z) {
      snap.classList.remove("on");
      return;
    }
    const [l, t, w, hh] = z.box;
    if (snap.hidden) {
      snap.hidden = false;
      snap.style.cssText = `left:${l + w / 2}px;top:${t + hh / 2}px;width:0;height:0`;
      snap.getBoundingClientRect();
    }
    snap.classList.add("on");
    snap.style.cssText = `left:${l + 6}px;top:${t + 6}px;width:${w - 12}px;height:${hh - 12}px`;
  });
  const endMove = () => {
    if (!mv) return;
    const m = mv;
    mv = null;
    if (!m.on) return;
    document.body.classList.remove("moving");
    ghost.hidden = true;
    snap.classList.remove("on");
    setTimeout(() => (snap.hidden = true), 160);
    const layer = zoneLayer();
    layer.classList.add("fade");
    setTimeout(() => (layer.hidden = true), 250);
    document.querySelector(".pane.lifted")?.classList.remove("lifted");
    if (m.remove) return closePanel(m.k);
    if (m.zone) placePanel(m.k, m.zone);
  };
  document.addEventListener("pointerup", endMove);
  document.addEventListener("pointercancel", endMove);
}

function ensurePanel(kind) {
  if (shown().includes(kind)) return refreshPanel(kind);
  const cs = app.layout.cols;
  if (cs.length < 3) cs.push({ w: 2, rows: [{ panel: kind, h: 1 }] });
  else {
    const c = [...cs].reverse().find(c => c.rows.length === 1 && !PANELS[c.rows[0].panel].main);
    if (c) c.rows.push({ panel: kind, h: 1 });
    else {
      const side = [...cs].reverse().flatMap(c => c.rows).find(r => !PANELS[r.panel].main);
      if (side) side.panel = kind;
      else cs[cs.length - 1].rows.push({ panel: kind, h: 1 });
    }
  }
  renderPanes();
}

function renderHelp() {
  $("#help-keys").innerHTML = KEYS.map(([k, v]) => `<tr><td><kbd>${esc(k)}</kbd></td><td>${esc(v)}</td></tr>`).join("");
}

async function start() {
  setTheme(app.settings.theme);
  setLang(app.settings.lang);
  setSize(app.settings.size);
  renderHelp();
  bind();
  $("#st-left").textContent = "Loading the Functor core…";
  await load(new URL("core.wasm", document.baseURI).href);
  const myStd = store.get("std", null);
  if (myStd) applyStd(myStd, true);
  const saved = store.get("tabs", null);
  if (saved && saved.length) {
    for (const s of saved) {
      const t = { id: ++tabSeq, name: s.name, text: s.text, saved: s.saved, handle: null, np: null, src: null };
      app.tabs.push(t);
    }
    app.cur = app.tabs[Math.max(0, store.get("cur", 0))]?.id ?? app.tabs[0].id;
  } else {
    app.tabs.push({ id: ++tabSeq, name: "Sample.fn", text: SAMPLE, saved: SAMPLE, handle: null, np: null, src: null });
    app.cur = tabSeq;
  }
  if (!app.layout || !app.layout.cols || !app.layout.cols.length) app.layout = { cols: [{ w: 3, rows: [{ panel: "notepad", h: 1 }] }, { w: 2, rows: [{ panel: "page", h: 1 }] }] };
  renderTabs();
  renderPanes();
  compileNow();
}

start();
