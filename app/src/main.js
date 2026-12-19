import { EditorState, Annotation } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { load, core, defLines } from "./core.js";
import { newNotepad, redrawAll } from "./notepad.js";
import { newSource } from "./source.js";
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
  notepad: { name: "Notepad", main: true },
  writer: { name: "Writer", main: true },
  source: { name: "Short source", main: true },
  page: { name: "Page view" },
  problems: { name: "Errors and warnings" },
  symbols: { name: "Symbol builder" },
  std: { name: "Compiled source" },
  search: { name: "Search" },
  spelling: { name: "Spelling" },
  reference: { name: "Reference" },
  stdedit: { name: "Standard package" },
};

const POP = ["page", "problems", "std"];
const POPPED = new URLSearchParams(location.search).get("pop");
const chan = "BroadcastChannel" in window ? new BroadcastChannel("functor-app") : null;

function popOut(kind) {
  const u = new URL(location.href);
  u.search = "?pop=" + kind;
  const w = window.open(u.href, "functor-" + kind, "popup,width=820,height=900");
  if (!w) return alertBox("The browser stopped the new window. Allow pop-ups for this page and try again.");
  const i = app.panes.findIndex(p => p.panel === kind);
  if (i >= 0 && app.panes.length > 1) closePane(i);
}

function sendPaper() {
  if (!chan || POPPED || !app.paper) return;
  const t = tab();
  chan.postMessage({ paper: app.paper, std: core.std(), defs: t ? defLines(t.text) : "", name: t ? t.name : "" });
}

const ICON = {
  fold: '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="m4 10 4-4 4 4"/></svg>',
  unfold: '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="m4 6 4 4 4-4"/></svg>',
  close: '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="m4.5 4.5 7 7M11.5 4.5l-7 7"/></svg>',
  grip: '<svg viewBox="0 0 16 16" aria-hidden="true" class="fill"><circle cx="6" cy="4" r="1.1"/><circle cx="10" cy="4" r="1.1"/><circle cx="6" cy="8" r="1.1"/><circle cx="10" cy="8" r="1.1"/><circle cx="6" cy="12" r="1.1"/><circle cx="10" cy="12" r="1.1"/></svg>',
};

const KEYS = [
  ["Ctrl+K", "Search or run a command"],
  ["Ctrl+N", "New tab"],
  ["Ctrl+O", "Open a file"],
  ["Ctrl+S", "Save"],
  ["Ctrl+Shift+S", "Save as"],
  ["Ctrl+W", "Close the tab"],
  ["Ctrl+F", "Search or run a command"],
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

const app = {
  tabs: [],
  cur: null,
  panes: store.get("panes", [{ panel: "notepad", w: 3 }, { panel: "page", w: 2 }]),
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
  for (const p of app.panes) refreshPanel(p.panel);
  if (app.search.q) runSearch(app.search.q, false);
  sendPaper();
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

function paneTools(kind) {
  const src = app.bars["src-" + kind];
  if (kind === "notepad" || kind === "writer")
    return `<button class="chip" data-tool="src" data-k="${kind}" aria-pressed="${!!src}" title="Show the short source under the maths you edit">Maths source</button><select class="chip" data-tool="lang" aria-label="Spelling language"><option value="en-GB"${app.settings.lang === "en-GB" ? " selected" : ""}>English (UK)</option><option value="en-US"${app.settings.lang === "en-US" ? " selected" : ""}>English (US)</option></select>`;
  const pop = POP.includes(kind) && !POPPED ? `<button class="chip" data-tool="pop" data-k="${kind}" title="Open this panel in its own window">Pop out</button>` : "";
  if (kind === "page") return `<button class="chip" data-tool="pdf" title="Print or save as PDF">Print</button>${pop}`;
  if (kind === "problems") return pop;
  if (kind === "stdedit") return `<span class="chip-note" id="std-state">${store.get("std", null) ? "Changed" : "Default"}</span><button class="chip" data-tool="std-reset" title="Go back to the standard package that comes with Functor">Reset</button>`;
  if (kind === "reference") return `<button class="chip" data-tool="ref-tab" title="Open the reference in a new browser tab">Open in a tab</button>`;
  if (kind === "std") return pop;
  return "";
}

function renderPanes() {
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
  main.style.gridTemplateColumns = app.panes.map((p, i) => `minmax(0,${p.w}fr)${i < app.panes.length - 1 ? " 6px" : ""}`).join(" ");
  const closable = app.panes.length > 1;
  app.panes.forEach((p, i) => {
    const sec = document.createElement("section");
    const isMain = PANELS[p.panel].main;
    const folded = !!app.bars["fold-" + p.panel];
    sec.className = "pane" + (isMain ? " main" : " side") + (folded ? " folded" : "") + (app.bars["src-" + p.panel] ? " src-on" : "");
    sec.dataset.i = i;
    sec.dataset.k = p.panel;
    sec.setAttribute("aria-label", PANELS[p.panel].name);
    sec.innerHTML = `<header class="pane-head" data-i="${i}"><span class="grip" title="Drag to move this panel">${ICON.grip}</span><span class="pane-title">${PANELS[p.panel].name}</span><span class="pane-tools">${paneTools(p.panel)}</span><span class="pane-end"><button class="icon ghost" data-fold="${p.panel}" aria-expanded="${!folded}" aria-label="${folded ? "Show" : "Hide"} the bar of ${PANELS[p.panel].name}" title="${folded ? "Show" : "Hide"} this bar">${folded ? ICON.unfold : ICON.fold}</button>${closable ? `<button class="icon ghost" data-close-pane="${i}" aria-label="Close ${PANELS[p.panel].name}" title="Close this panel">${ICON.close}</button>` : ""}</span></header><div class="pane-body" id="pb-${p.panel}"></div>`;
    main.append(sec);
    if (i < app.panes.length - 1) {
      const s = document.createElement("div");
      s.className = "split";
      s.dataset.i = i;
      s.setAttribute("role", "separator");
      main.append(s);
    }
    mountPanel(p.panel, sec.querySelector(".pane-body"));
  });
  if (!POPPED) store.set("panes", app.panes);
  renderViewBar();
  if (!matchMedia("(prefers-reduced-motion: reduce)").matches) {
    for (const sec of main.querySelectorAll(".pane")) {
      const o = before[sec.dataset.k];
      const n = sec.getBoundingClientRect();
      if (o) {
        if (Math.abs(o.left - n.left) < 1 && Math.abs(o.width - n.width) < 1) continue;
        sec.animate([{ transform: `translate(${o.left - n.left}px,0)`, clipPath: `inset(0 ${Math.max(0, n.width - o.width)}px 0 0)` }, { transform: "none", clipPath: "inset(0 0 0 0)" }], { duration: 220, easing: "cubic-bezier(.2,.7,.2,1)" });
      } else sec.animate([{ opacity: 0, transform: "scale(.98)" }, { opacity: 1, transform: "none" }], { duration: 200, easing: "ease-out" });
    }
  }
}

function mountStd(el) {
  el.innerHTML = `<div class="stde"><p class="hint">Every file loads these lines first. A change counts for all your files on this computer. A sym or type line in a file wins over a line here.</p><div id="std-diags"></div><div class="stde-ed"></div></div>`;
  app.views.stdedit = newSource(el.querySelector(".stde-ed"), core.std(), () => {
    clearTimeout(mountStd.t);
    mountStd.t = setTimeout(applyStd, 350);
  });
}

function applyStd(text = app.views.stdedit ? app.views.stdedit.state.doc.toString() : null, quiet = false) {
  if (text === null) return;
  const same = text === core.stdDefault();
  const diags = core.setStd(same ? "" : text);
  store.set("std", same ? null : text);
  const st = document.getElementById("std-state");
  if (st) st.textContent = same ? "Default" : "Changed";
  const box = document.getElementById("std-diags");
  if (box) box.innerHTML = diags.length ? `<ul class="probs">${diags.map(d => `<li><span class="e">Line ${d.line}: ${esc(d.text)}</span></li>`).join("")}</ul>` : "";
  if (quiet) return;
  redrawAll([app.views.notepad, app.views.writer]);
  compileNow();
}

function closePane(i) {
  if (app.panes.length < 2) return;
  const [gone] = app.panes.splice(i, 1);
  if (!app.panes.some(p => PANELS[p.panel].main)) app.panes[0].panel = gone.panel;
  renderPanes();
}

function mountPanel(kind, el) {
  const t = tab();
  if (EDITORS.includes(kind)) {
    const make = kind === "source" ? newSource : (p, d, f) => newNotepad(p, d, f, kind === "notepad");
    app.views[kind] = make(el, t.text, u => edited(kind, u));
    const st = t.st && t.st[kind];
    if (st && st.doc.toString() === t.text) app.views[kind].setState(st);
  } else if (kind === "symbols") mountSymbols(el);
  else if (kind === "stdedit") mountStd(el);
  else if (kind === "reference") el.innerHTML = `<iframe class="ref-frame" src="reference.html" title="Functor reference"></iframe>`;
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
    const mine = defLines(tab().text);
    el.innerHTML = `<div class="stdp"><h3>Your definitions</h3>${mine ? `<pre>${esc(mine)}</pre>` : '<p class="hint">This file has no sym or type lines. Add one anywhere, for example <code>sym ?a.q = ?a.attach(top,dot)</code>.</p>'}<h3>Outline</h3>${
      app.paper.outline.length ? `<ul class="outline">${app.paper.outline.map(h => `<li style="padding-left:${(h.level - 1) * 14}px"><button data-line="${h.line}">${esc(h.text)}</button></li>`).join("")}</ul>` : '<p class="hint">No headings yet.</p>'
    }<h3>Standard package (std)</h3><p class="hint">Every file loads this first. It is the same file as <code>core/std/math.fn</code>.</p><pre class="std">${esc(core.std())}</pre></div>`;
  } else if (kind === "search") {
    el.innerHTML = `<div class="searchp"><input id="sp-q" type="search" placeholder="Search this file" aria-label="Search this file" value="${esc(app.search.q)}"><div id="sp-hits"></div></div>`;
    renderHits(el.querySelector("#sp-hits"));
  } else if (kind === "spelling") {
    runSpelling(el);
  } else if (kind === "symbols") {
    refreshPalette();
  }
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
  bar.innerHTML = chain.map((h, i) => `<button data-here="${hs.indexOf(h)}">${esc(h.textContent.trim())}</button>`).join('<span class="sep">›</span>');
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
function mountSymbols(el) {
  el.innerHTML = `<div class="symp"><p class="hint">Build a unit symbol. Type its short source; a space finishes each unit.</p><div id="sym-field" class="sym-field" tabindex="-1"></div><div class="row"><button id="sym-insert">Insert in the text</button><button id="sym-clear">Clear</button></div><div id="sym-long" class="mono"></div><h3>Palette</h3><input id="sym-q" type="search" placeholder="Filter names, for example arrow or hat" aria-label="Filter the palette"><div id="sym-pal" class="pal"></div></div>`;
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
      },
      onExit: () => {},
    });
  };
  host.addEventListener("pointerdown", e => {
    if (host.classList.contains("mf")) return;
    e.preventDefault();
    start(el.dataset.src || "");
  });
  el.dataset.src = store.get("symbol", "x.hat");
  core.setDefs(defLines(tab().text));
  host.innerHTML = `<div class="mf-draw">${core.draw(el.dataset.src, true).svg}</div><div class="hint">Click to edit</div>`;
  symStart = start;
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
  const defs = w.defs.filter(d => !q || d.form.toLowerCase().includes(q) || (d.meaning || "").toLowerCase().includes(q)).slice(0, 80);
  const glyphs = w.glyphs.filter(g => !q || g.toLowerCase().includes(q)).slice(0, 160);
  core.setDefs(defLines(tab().text));
  el.innerHTML =
    `<h4>Forms from the std</h4><div class="forms">${defs.map(d => `<button class="form" data-ins="${esc(d.form.replace(/\?[a-z]+/g, "()"))}" title="${esc(d.meaning || "")}"><code>${esc(d.form)}</code>${d.meaning ? `<span>${esc(d.meaning)}</span>` : ""}</button>`).join("")}</div>` +
    `<h4>Glyph names</h4><div class="glyphs">${glyphs
      .map(g => {
        const d = core.draw(g, false);
        return `<button class="g" data-ins="${esc(g)}" title="${esc(g)}">${d.errors.length ? esc(g) : d.svg}<span>${esc(g)}</span></button>`;
      })
      .join("")}</div>`;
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

function renderViewBar() {
  const vb = $("#viewbar");
  vb.innerHTML = `<span class="vb-title">Work panels</span>${app.panes
    .map(
      (p, i) =>
        `<label class="vb-slot">${app.panes.length === 1 ? "Pane" : ["Left", app.panes.length === 3 ? "Middle" : "Right", "Right"][i]}<select data-slot="${i}">${Object.entries(PANELS)
          .map(([k, v]) => `<option value="${k}"${k === p.panel ? " selected" : ""}>${v.name}</option>`)
          .join("")}</select></label>`
    )
    .join("")}<span class="vb-sep"></span><button data-vb="add"${app.panes.length >= 3 ? " disabled" : ""}>Add a pane</button><button data-vb="remove"${app.panes.length <= 1 ? " disabled" : ""}>Remove a pane</button><button data-vb="flip"${app.panes.length < 2 ? " disabled" : ""}>Flip L/R</button><button data-vb="done" class="primary">Done</button>`;
}

function setPanel(i, kind) {
  const j = app.panes.findIndex(p => p.panel === kind);
  if (j >= 0 && j !== i) app.panes[j].panel = app.panes[i].panel;
  app.panes[i].panel = kind;
  if (!app.panes.some(p => PANELS[p.panel].main)) {
    alertBox("Keep at least one main pane: the Notepad or the short source.");
    app.panes[i].panel = j >= 0 ? app.panes[j].panel : "notepad";
  }
  renderPanes();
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
  ["View: work panels", () => toggleView(true)],
  ["Export options", () => openDialog("dlg-export")],
  ["Print", () => printPage()],
  ["Keyboard keys", () => openDialog("dlg-help")],
  ["Reference", () => ensurePanel("reference")],
  ["Edit the standard package", () => ensurePanel("stdedit")],
  ["Export PDF", () => printPage()],
  ["Load the sample file", () => newTab("Sample.fn", SAMPLE)],
];

function renderCmds(q) {
  const lq = q.replace(/^>\s*/, "").toLowerCase();
  const items = lq ? KEEP.map((k, i) => [k, i]).filter(([k]) => k[0].toLowerCase().includes(lq)).slice(0, 6) : [];
  $("#qs-cmds").innerHTML = items.length ? `<div class="qs-h">Commands</div>${items.map(([k, i], n) => `<button class="cmd${n === 0 ? " on" : ""}" data-keep="${i}">${esc(k[0])}</button>`).join("")}` : "";
  return items.length;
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
  if (app.panes.some(p => p.panel === "spelling")) refreshPanel("spelling");
}

function setSize(v) {
  app.settings.size = v;
  document.documentElement.style.setProperty("--doc-size", v + "px");
  store.set("settings", app.settings);
}

function toggleView(on) {
  document.body.classList.toggle("viewing", on);
  $("#viewbar").hidden = !on;
  $("#topbar").hidden = on;
  if (on) renderViewBar();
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

function doExport(kind, opts = {}) {
  const t = tab();
  const base = (t.name || "Untitled").replace(/\.fn$/, "");
  if (kind === "fn") download(base + ".fn", t.text, "text/plain");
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
    if (el.dataset.fold) {
      const k = "fold-" + el.dataset.fold;
      app.bars[k] = !app.bars[k];
      store.set("bars", app.bars);
      return renderPanes();
    }
    if (el.dataset.closePane !== undefined) return closePane(+el.dataset.closePane);
    if (el.dataset.tool === "src") {
      const k = "src-" + el.dataset.k;
      app.bars[k] = !app.bars[k];
      store.set("bars", app.bars);
      el.setAttribute("aria-pressed", String(app.bars[k]));
      el.closest(".pane").classList.toggle("src-on", app.bars[k]);
      return;
    }
    if (el.dataset.tool === "pdf" || el.id === "pdf") return printPage();
    if (el.dataset.tool === "std-reset") {
      const d = core.stdDefault();
      if (app.views.stdedit) app.views.stdedit.dispatch({ changes: { from: 0, to: app.views.stdedit.state.doc.length, insert: d } });
      return applyStd(d);
    }
    if (el.dataset.here !== undefined) {
      const h = document.querySelectorAll("#pb-page .page :is(h2,h3,h4,h5,h6)")[+el.dataset.here];
      const sc = document.getElementById("pb-page");
      if (h && sc) sc.scrollBy({ top: h.getBoundingClientRect().top - sc.getBoundingClientRect().top - 40, behavior: "smooth" });
      return;
    }
    if (el.dataset.tool === "pop") return popOut(el.dataset.k);
    if (el.dataset.tool === "ref-tab") return window.open("reference.html", "_blank", "noopener");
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
    if (el.id === "sym-clear") return symStart && symStart("");
    if (el.dataset.vb) {
      const v = el.dataset.vb;
      if (v === "done") return toggleView(false);
      if (v === "add" && app.panes.length < 3) {
        const free = Object.keys(PANELS).find(k => !app.panes.some(p => p.panel === k));
        app.panes.push({ panel: free, w: 2 });
      }
      if (v === "remove" && app.panes.length > 1) {
        app.panes.pop();
        if (!app.panes.some(p => PANELS[p.panel].main)) app.panes[0].panel = "notepad";
      }
      if (v === "flip") app.panes.reverse();
      return renderPanes();
    }
    if (el.dataset.line !== undefined && (el.tagName === "BUTTON" || el.closest(".page"))) {
      const at = el.dataset.at;
      if (POPPED) return chan && chan.postMessage({ jump: +el.dataset.line, at: at !== undefined ? [+at, +at + +el.dataset.len] : null });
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
    else if (id === "view") toggleView(true);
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
      if (m === "reference") ensurePanel("reference");
      if (m === "stdedit") ensurePanel("stdedit");
      if (m === "x-fn") doExport("fn");
      if (m === "x-html") doExport("html");
      if (m === "x-opts") openDialog("dlg-export");
      if (m === "print") doExport("print");
    } else if (el.classList.contains("dlg-close")) closeDialogs();
    else if (id === "x-go") {
      const f = new FormData($("#x-form"));
      closeDialogs();
      doExport(f.get("fmt"), { size: f.get("size"), margin: f.get("margin") });
    }
  });
  $("#scrim").addEventListener("click", closeDialogs);
  document.addEventListener("change", e => {
    const s = e.target;
    if (s.dataset.tool === "lang") setLang(s.value);
    if (s.matches("[data-slot]")) setPanel(+s.dataset.slot, s.value);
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
    const cmd = qs.value.startsWith(">");
    renderCmds(qs.value);
    runSearch(cmd ? "" : qs.value);
    $("#qs-pop").hidden = !qs.value;
    $("#qs-pop").classList.toggle("cmd-only", cmd);
    if (app.search.hits.length) goHit();
  });
  qs.addEventListener("focus", () => ($("#qs-pop").hidden = !qs.value));
  qs.addEventListener("keydown", e => {
    const top = $("#qs-cmds .cmd.on");
    if (e.key === "Enter" && top && (qs.value.startsWith(">") || !app.search.hits.length)) {
      e.preventDefault();
      top.click();
    } else if (e.key === "Enter" || e.key === "ArrowDown") {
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
  });

  document.addEventListener("keydown", e => {
    const mod = e.ctrlKey || e.metaKey;
    const k = e.key.toLowerCase();
    if (e.key === "Escape") closeDialogs();
    if (!mod) return;
    if (k === "k") {
      e.preventDefault();
      qs.focus();
      qs.select();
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
  const panes = $("#panes");
  let drag = null;
  panes.addEventListener("pointerdown", e => {
    const s = e.target.closest(".split");
    if (!s) return;
    const i = +s.dataset.i;
    const a = s.previousElementSibling.getBoundingClientRect();
    const b = s.nextElementSibling.getBoundingClientRect();
    drag = { i, x: e.clientX, wa: a.width, wb: b.width, sum: app.panes[i].w + app.panes[i + 1].w };
    s.setPointerCapture(e.pointerId);
  });
  panes.addEventListener("pointermove", e => {
    if (!drag) return;
    const dx = e.clientX - drag.x;
    const wa = Math.max(160, drag.wa + dx);
    const wb = Math.max(160, drag.wb - dx);
    app.panes[drag.i].w = (drag.sum * wa) / (wa + wb);
    app.panes[drag.i + 1].w = (drag.sum * wb) / (wa + wb);
    panes.style.gridTemplateColumns = app.panes.map((p, i) => `minmax(0,${p.w}fr)${i < app.panes.length - 1 ? " 6px" : ""}`).join(" ");
  });
  panes.addEventListener("pointerup", () => {
    if (drag) store.set("panes", app.panes);
    drag = null;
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
  const zoneAt = (x, y) => {
    const sec = document.elementsFromPoint(x, y).map(n => n.closest && n.closest(".pane")).find(Boolean);
    if (!sec) return null;
    const r = sec.getBoundingClientRect();
    const f = (x - r.left) / r.width;
    const j = +sec.dataset.i;
    const side = f < 0.3 ? "left" : f > 0.7 ? "right" : "mid";
    if (j === mv.i && side === "mid") return null;
    if (side !== "mid" && (j === mv.i || (side === "left" && j === mv.i + 1) || (side === "right" && j === mv.i - 1))) return null;
    const box = side === "left" ? [r.left, r.top, r.width / 2, r.height] : side === "right" ? [r.left + r.width / 2, r.top, r.width / 2, r.height] : [r.left, r.top, r.width, r.height];
    return { j, side, box };
  };
  document.addEventListener("pointerdown", e => {
    const h = e.target.closest(".pane-head");
    if (!h || e.button !== 0 || e.target.closest("button, select, input")) return;
    mv = { i: +h.dataset.i, x: e.clientX, y: e.clientY, on: false, zone: null, id: e.pointerId };
  });
  document.addEventListener("pointermove", e => {
    if (!mv || e.pointerId !== mv.id) return;
    if (!mv.on) {
      if (Math.hypot(e.clientX - mv.x, e.clientY - mv.y) < 6) return;
      mv.on = true;
      document.body.classList.add("moving");
      document.querySelector(`.pane[data-i="${mv.i}"]`)?.classList.add("lifted");
      ghost.textContent = PANELS[app.panes[mv.i].panel].name;
      ghost.hidden = false;
    }
    e.preventDefault();
    ghost.style.transform = `translate(${e.clientX + 12}px,${e.clientY + 10}px)`;
    const z = zoneAt(e.clientX, e.clientY);
    mv.zone = z;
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
    snap.dataset.side = z.side;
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
    const z = m.zone;
    if (!z) return renderPanes();
    if (z.side === "mid") [app.panes[m.i], app.panes[z.j]] = [app.panes[z.j], app.panes[m.i]];
    else {
      const [p] = app.panes.splice(m.i, 1);
      let j = z.j > m.i ? z.j - 1 : z.j;
      app.panes.splice(z.side === "left" ? j : j + 1, 0, p);
    }
    renderPanes();
  };
  document.addEventListener("pointerup", endMove);
  document.addEventListener("pointercancel", endMove);
}

function ensurePanel(kind) {
  if (app.panes.some(p => p.panel === kind)) return refreshPanel(kind);
  if (app.panes.length < 3) app.panes.push({ panel: kind, w: 2 });
  else {
    const i = app.panes.findIndex(p => !PANELS[p.panel].main && p.panel !== kind);
    app.panes[i >= 0 ? i : app.panes.length - 1].panel = kind;
  }
  renderPanes();
}

function renderHelp() {
  $("#help-keys").innerHTML = KEYS.map(([k, v]) => `<tr><td><kbd>${esc(k)}</kbd></td><td>${esc(v)}</td></tr>`).join("");
}

async function startPopped() {
  document.body.classList.add("popped");
  setTheme(app.settings.theme);
  setSize(app.settings.size);
  bind();
  app.panes = [{ panel: POPPED, w: 1 }];
  document.title = PANELS[POPPED] ? PANELS[POPPED].name + " · Functor" : "Functor";
  await load(new URL("core.wasm", document.baseURI).href);
  app.tabs.push({ id: ++tabSeq, name: "", text: "", saved: "", handle: null });
  app.cur = tabSeq;
  renderPanes();
  $("#st-left").textContent = "Waiting for the main window…";
  if (!chan) return;
  chan.onmessage = e => {
    const m = e.data;
    if (!m.paper) return;
    if (m.std !== core.std()) core.setStd(m.std === core.stdDefault() ? "" : m.std);
    tab().text = m.defs;
    tab().name = m.name;
    app.paper = m.paper;
    $("#st-left").textContent = m.name;
    for (const p of app.panes) refreshPanel(p.panel);
  };
  chan.postMessage({ hello: true });
}

async function start() {
  if (POPPED && PANELS[POPPED]) return startPopped();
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
  if (!app.panes.length || !app.panes.every(p => PANELS[p.panel])) app.panes = [{ panel: "notepad", w: 3 }, { panel: "page", w: 2 }];
  renderTabs();
  renderPanes();
  compileNow();
  if (chan)
    chan.onmessage = e => {
      const m = e.data;
      if (m.hello) sendPaper();
      if (m.jump) jumpLine(m.jump, m.at);
    };
}

start();
