import { EditorView, basicSetup } from 'codemirror';
import { EditorState } from '@codemirror/state';
import { keymap } from '@codemirror/view';
import { indentWithTab } from '@codemirror/commands';
import { forceLinting } from '@codemirror/lint';
import { loadFunctor, loadNative, isDesktop } from './functor.js';
import { functorLanguage, functorHighlight, functorCompletion, functorLinter } from './lang.js';
import { createInspector, traceAt } from './inspector.js';
import { createDock } from './dock.js';
import { patch } from './parts.js';
import { spellCheck } from './spell/index.js';
import { spellPanel } from './spell/panel.js';
import { speller, LANGS } from './spell/index.js';
import { createPalette } from './palette.js';
import { createSync, jumpMark } from './sync.js';
import { createPages } from './pages.js';
import { notepad, notepadMode } from './notepad.js';
import { toggleMark, toggleDisplayMath, openReplace, insertStamp } from './keys.js';
import { openSearchPanel, gotoLine, findNext, findPrevious } from '@codemirror/search';
import { createShortcuts } from './shortcuts.js';
import sample from '../../examples/sample.fn?raw';
import docCss from './doc.css?raw';
import refsJs from './refs.js?raw';
import './refs.js';
import './app.css';
import './doc.css';
import './fonts.css';
import lmRegular from './fonts/functor-lm-regular.woff2?url';
import lmItalic from './fonts/functor-lm-italic.woff2?url';
import lmBold from './fonts/functor-lm-bold.woff2?url';
import lmBoldItalic from './fonts/functor-lm-bolditalic.woff2?url';
import lmMono from './fonts/functor-lm-mono.woff2?url';

const KEY_SRC = 'functor.source';
const KEY_NAME = 'functor.name';
const KEY_DARK = 'functor.dark';
const KEY_PAGED = 'functor.paged';
const KEY_TABS = 'functor.tabs';
const KEY_MODE = 'functor.mode';
const KEY_NOTEPAD = 'functor.notepad';
const EMPTY = '---\nfunctor: 1\n---\n\n';
const BLANK = '---\nfunctor: 1\ntitle: Untitled\n---\n\n# Start\n\nWrite $x.hat$ here.\n';

const store = {
  get(k) {
    try { return localStorage.getItem(k); } catch { return null; }
  },
  set(k, v) {
    try { localStorage.setItem(k, v); } catch {}
  },
};

const $ = (id) => document.getElementById(id);
const statusEl = $('status');
const previewEl = $('preview');
const nameEl = $('name');
const tabsEl = $('tabs');
const rightEl = document.querySelector('.right');

let fn;
let inspect = () => {};
let dock = null;
let sync = null;
let flowSync = null;
let pageSync = null;
let pages = null;
let last = null;
let timer = 0;
let view;
let wanted = null;
let running = null;
let extensions = [];
let tabs = [];
let active = null;
let nextId = 1;
let reading = false;
let writing = false;
let palette = null;
let shortcuts = null;

let widthPt = 0;
let lastSrc = null;
let resizeTimer = 0;

function contentWidthPt() {
  const doc = previewEl.querySelector('.fn-doc');
  if (!doc) return 0;
  const cs = getComputedStyle(doc);
  const px = doc.clientWidth - parseFloat(cs.paddingLeft) - parseFloat(cs.paddingRight);
  return Math.round(px * 0.75 * 100) / 100;
}

function rebreak() {
  const w = contentWidthPt();
  if (w > 0 && Math.abs(w - widthPt) > 0.5 && lastSrc !== null) {
    widthPt = w;
    render(lastSrc);
  }
}

new ResizeObserver(() => {
  clearTimeout(resizeTimer);
  resizeTimer = setTimeout(rebreak, 80);
}).observe(previewEl);

function render(src) {
  lastSrc = src;
  pages?.update(src);
  wanted = src;
  if (!running) running = pump();
  return running;
}

async function pump() {
  try {
    while (wanted !== null) {
      const src = wanted;
      wanted = null;
      const out = await fn.compile(src, widthPt);
      if (wanted === null) show(out);
    }
  } finally {
    running = null;
  }
}

let flowStale = false;
let chrome = 0;

function drawFlow() {
  flowStale = false;
  patch(previewEl, last);
  if (window.functorNotes) window.functorNotes(previewEl);
}

function show(out) {
  last = out;
  if (active) active.out = out;
  if (view) notepadMode.feed(view, out);
  if (previewEl.hidden) flowStale = true;
  else drawFlow();
  if (!chrome) chrome = requestAnimationFrame(() => {
    chrome = 0;
    setTimeout(updateChrome, 0);
  });
}

function updateChrome() {
  if (!last) return;
  if (!previewEl.hidden) rebreak();
  const errors = last.diagnostics.filter((d) => d.severity === 'error').length;
  const warnings = last.diagnostics.length - errors;
  const parts = [fn.native ? `Compiled in ${last.nativeMs.toFixed(1)} ms (native)` : `Compiled in ${last.ms.toFixed(1)} ms`];
  parts.push(`${last.stats.rendered} of ${last.stats.rendered + last.stats.reused} blocks new`);
  parts.push(`glyphs: ${last.stats.hits} cached, ${last.stats.built} built, ${last.stats.fromFont} from font`);
  statusEl.textContent = parts.join(' · ');
  statusEl.title = `${statusEl.textContent} · ${errors ? `${errors} error${errors > 1 ? 's' : ''}` : 'no errors'}${warnings ? ` · ${warnings} warning${warnings > 1 ? 's' : ''}` : ''}`;
  statusEl.className = 'status ' + (errors ? 'bad' : warnings ? 'warn' : 'ok');
  $('n-err').textContent = errors;
  $('n-warn').textContent = warnings;
  $('show-problems').classList.toggle('none', !errors && !warnings);
  $('show-problems').setAttribute('aria-label', `Problems: ${errors} error${errors === 1 ? '' : 's'}, ${warnings} warning${warnings === 1 ? '' : 's'}`);
  const preset = /\bfn-style-(\w+)/.exec(last.html || '');
  $('preset').textContent = preset ? preset[1][0].toUpperCase() + preset[1].slice(1) : '';
  $('preset').title = 'Document style preset';
  dock?.update('problems', last.diagnostics);
  if (view) {
    sync?.mark();
    inspectCursor(view.state);
    forceLinting(view);
    if (view.hasFocus) view.dispatch({ effects: EditorView.scrollIntoView(view.state.selection.main.head, { y: 'nearest' }) });
  }
}

function applyFix(fix) {
  const doc = view.state.doc;
  if (fix.line > doc.lines || fix.endLine > doc.lines) return;
  const from = doc.line(fix.line).from + fix.col - 1;
  const to = doc.line(fix.endLine).from + fix.endCol - 1;
  if (doc.sliceString(from, to) !== fix.source) return;
  view.dispatch({ changes: { from, to, insert: fix.text }, selection: { anchor: from + fix.text.length } });
  view.focus();
}

function fixFor(t) {
  if (!t || !last || t.form !== 'hand') return null;
  for (const d of last.diagnostics) {
    if (d.line !== t.line || d.col < t.col || (d.line === t.endLine && d.col > t.endCol)) continue;
    const m = /Write `([^`]+)`/.exec(d.hint || '');
    if (m) return { text: m[1], source: t.source, line: t.line, col: t.col, endLine: t.endLine, endCol: t.endCol };
  }
  return null;
}

function previewGlyph(t) {
  if (!t) return '';
  for (const svg of previewEl.querySelectorAll('svg.fn-math')) {
    if (svg.getAttribute('aria-label') === t.source) return svg.outerHTML;
  }
  return '';
}

const HEADING = /^(#{1,6})\s+(.*?)\s*(\{[^}]*\})?\s*$/;

function crumbAt(state) {
  const doc = state.doc;
  const at = doc.lineAt(state.selection.main.head);
  const path = [];
  let need = 7;
  for (let n = at.number; n >= 1 && n > at.number - 4000 && need > 1; n--) {
    const m = HEADING.exec(doc.line(n).text);
    if (m && m[1].length < need) {
      need = m[1].length;
      path.unshift(m[2]);
    }
  }
  $('crumb').textContent = path.join(' › ');
  $('cursor').textContent = `Ln ${at.number}, Col ${state.selection.main.head - at.from + 1}`;
}

function jumpTo(lineNo, col, fix) {
  if (fix) return applyFix(fix);
  const doc = view.state.doc;
  const line = doc.line(Math.min(Math.max(lineNo, 1), doc.lines));
  const pos = Math.min(line.from + col - 1, line.to);
  view.dispatch({ selection: { anchor: pos }, scrollIntoView: true });
  view.focus();
}

function inspectCursor(state) {
  crumbAt(state);
  if (!last || !last.traces) return inspect(null);
  const head = state.selection.main.head;
  const line = state.doc.lineAt(head);
  inspect(traceAt(last.traces, line.number, head - line.from + 1));
}

function schedule(src) {
  const now = fn.native || fn.worker;
  if (now) render(src);
  clearTimeout(timer);
  timer = setTimeout(() => {
    if (!now) render(src);
    markDirty();
    saveSession();
  }, now ? 300 : 60);
}

function setSource(text) {
  const head = Math.min(view.state.selection.main.head, text.length);
  view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: text }, selection: { anchor: head } });
}

function textOf(tab) {
  return tab === active ? view.state.doc.toString() : tab.state.doc.toString();
}

function isDirty(tab) {
  return fn.native && textOf(tab) !== tab.saved;
}

function markDirty() {
  for (const el of tabsEl.querySelectorAll('.tab')) {
    const tab = tabs.find((t) => t.id === Number(el.dataset.id));
    if (tab) el.classList.toggle('dirty', isDirty(tab));
  }
  if (!fn.native) return;
  document.title = `${isDirty(active) ? '• ' : ''}${fileName()} · Functor`;
  fn.setTitle(document.title).catch(() => {});
}

function makeTab({ path = null, name, text, saved = text }) {
  return { id: nextId++, path, name, saved, state: EditorState.create({ doc: text, extensions }), scroll: 0, previewScroll: 0, out: null };
}

function freeName() {
  const used = new Set(tabs.map((t) => t.name));
  for (let i = 1; ; i++) {
    const n = i === 1 ? 'untitled.fn' : `untitled-${i}.fn`;
    if (!used.has(n)) return n;
  }
}

function stash() {
  if (!active) return;
  active.state = view.state;
  active.scroll = view.scrollDOM.scrollTop;
  active.previewScroll = rightEl.scrollTop;
}

function activate(tab) {
  if (tab === active) return;
  if (view) notepadMode.leave(view);
  stash();
  active = tab;
  view.setState(tab.state);
  notepadMode.redraw(view);
  nameEl.value = tab.name;
  last = tab.out;
  if (last) patch(previewEl, last);
  requestAnimationFrame(() => {
    view.scrollDOM.scrollTop = tab.scroll;
    rightEl.scrollTop = tab.previewScroll;
  });
  renderTabs();
  markDirty();
  saveSession();
  render(view.state.doc.toString()).then(() => { rightEl.scrollTop = tab.previewScroll; });
  if (!reading) view.focus();
}

function addTab(tab, at = tabs.indexOf(active) + 1) {
  tabs.splice(at > 0 ? at : tabs.length, 0, tab);
  activate(tab);
}

function newTab() {
  addTab(makeTab({ name: freeName(), text: BLANK }));
}

async function closeTab(tab) {
  if (isDirty(tab) && !(await fn.files.askDiscard(tab.name))) return;
  const i = tabs.indexOf(tab);
  tabs.splice(i, 1);
  if (fn.native && tab.path && !tabs.some((t) => t.path === tab.path)) fn.files.close(tab.path).catch(() => {});
  if (!tabs.length) tabs.push(makeTab({ name: freeName(), text: BLANK }));
  if (tab === active) {
    active = null;
    activate(tabs[Math.min(i, tabs.length - 1)]);
  } else {
    renderTabs();
    saveSession();
  }
}

function cycle(step) {
  const i = tabs.indexOf(active);
  activate(tabs[(i + step + tabs.length) % tabs.length]);
}

function renderTabs() {
  tabsEl.replaceChildren(
    ...tabs.map((tab) => {
      const el = document.createElement('div');
      el.className = 'tab';
      el.dataset.id = tab.id;
      el.setAttribute('role', 'tab');
      el.setAttribute('aria-selected', String(tab === active));
      el.tabIndex = tab === active ? 0 : -1;
      el.title = tab.path || tab.name;
      el.classList.toggle('dirty', isDirty(tab));
      const label = document.createElement('span');
      label.className = 'tab-name';
      label.textContent = tab.name;
      const close = document.createElement('button');
      close.className = 'tab-close';
      close.title = 'Close tab';
      close.setAttribute('aria-label', `Close ${tab.name}`);
      close.tabIndex = -1;
      close.textContent = '×';
      close.addEventListener('pointerdown', (e) => e.stopPropagation());
      close.addEventListener('click', (e) => {
        e.stopPropagation();
        closeTab(tab);
      });
      el.append(label, close);
      el.addEventListener('auxclick', (e) => {
        if (e.button === 1) closeTab(tab);
      });
      el.addEventListener('keydown', (e) => {
        if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
          cycle(e.key === 'ArrowRight' ? 1 : -1);
          tabsEl.querySelector('[aria-selected="true"]')?.focus();
        } else if (e.key === 'Delete') closeTab(tab);
      });
      el.addEventListener('pointerdown', (e) => dragTab(e, el, tab));
      return el;
    }),
  );
  const add = document.createElement('button');
  add.className = 'tab-add';
  add.title = fn.native ? 'New tab (Ctrl+T)' : 'New tab';
  add.setAttribute('aria-label', 'New tab');
  add.textContent = '+';
  add.addEventListener('click', newTab);
  tabsEl.append(add);
  tabsEl.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
}

function dragTab(e, el, tab) {
  if (e.button !== 0) return;
  const x0 = e.clientX;
  let moved = false;
  el.setPointerCapture(e.pointerId);
  const move = (ev) => {
    if (!moved && Math.abs(ev.clientX - x0) < 5) return;
    moved = true;
    el.classList.add('dragging');
    for (const other of tabsEl.querySelectorAll('.tab')) {
      if (other === el) continue;
      const r = other.getBoundingClientRect();
      const mid = r.left + r.width / 2;
      const before = other.compareDocumentPosition(el) & Node.DOCUMENT_POSITION_FOLLOWING;
      if (before && ev.clientX < mid && ev.clientX > r.left) other.before(el);
      else if (!before && ev.clientX > mid && ev.clientX < r.right) other.after(el);
    }
  };
  const up = () => {
    el.removeEventListener('pointermove', move);
    el.removeEventListener('pointerup', up);
    el.removeEventListener('pointercancel', up);
    el.classList.remove('dragging');
    if (moved) {
      const order = [...tabsEl.querySelectorAll('.tab')].map((n) => Number(n.dataset.id));
      tabs.sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id));
      saveSession();
    } else activate(tab);
  };
  el.addEventListener('pointermove', move);
  el.addEventListener('pointerup', up);
  el.addEventListener('pointercancel', up);
}

function saveSession() {
  if (!active) return;
  const list = tabs.map((t) => {
    const text = textOf(t);
    if (!fn.native) return { name: t.name, text };
    if (fn.mobile) return { path: t.path, name: t.name, text, saved: t.saved };
    const entry = { path: t.path, name: t.name };
    if (!t.path || text !== t.saved) entry.text = text;
    if (!t.path) entry.saved = t.saved;
    return entry;
  });
  store.set(KEY_TABS, JSON.stringify({ tabs: list, active: tabs.indexOf(active) }));
}

function readSession() {
  try {
    const s = JSON.parse(store.get(KEY_TABS));
    return s && Array.isArray(s.tabs) && s.tabs.length ? s : null;
  } catch {
    return null;
  }
}

async function restoreNative(session) {
  const out = [];
  for (const e of session?.tabs ?? []) {
    if (fn.mobile && typeof e.text === 'string') out.push(makeTab({ path: e.path ?? null, name: e.name || 'untitled.fn', text: e.text, saved: e.saved ?? e.text }));
    else if (e.path) {
      const doc = await fn.files.load(e.path).catch(() => null);
      if (doc) out.push(makeTab({ path: doc.path, name: doc.name, text: e.text ?? doc.text, saved: doc.text }));
      else if (e.text != null) out.push(makeTab({ name: e.name, text: e.text, saved: '' }));
    } else if (typeof e.text === 'string' && e.text !== sample) out.push(makeTab({ name: e.name || 'untitled.fn', text: e.text, saved: e.saved ?? '' }));
  }
  return out;
}

function restoreWeb(session) {
  if (session) return session.tabs.filter((e) => typeof e.text === 'string').map((e) => makeTab({ name: e.name || 'untitled.fn', text: e.text }));
  const src = store.get(KEY_SRC);
  if (src === null) return [];
  return [makeTab({ name: store.get(KEY_NAME) ?? 'untitled.fn', text: src })];
}

function openDoc(doc) {
  const have = tabs.find((t) => t.path === doc.path);
  if (have) return activate(have);
  const tab = makeTab({ path: doc.path, name: doc.name, text: doc.text });
  const blank = !active.path && textOf(active) === active.saved && tabs.length === 1;
  if (blank) {
    tabs = [tab];
    active = null;
    activate(tab);
  } else addTab(tab);
}

function useDoc(tab, doc) {
  const moved = tab.path && tab.path !== doc.path;
  if (moved && !tabs.some((t) => t !== tab && t.path === tab.path)) fn.files.close(tab.path).catch(() => {});
  tab.path = doc.path;
  tab.name = doc.name;
  tab.saved = doc.text;
  if (textOf(tab) !== doc.text) {
    if (tab === active) setSource(doc.text);
    else {
      tab.state = tab.state.update({ changes: { from: 0, to: tab.state.doc.length, insert: doc.text } }).state;
      tab.out = null;
    }
  }
  if (tab === active) nameEl.value = doc.name;
  renderTabs();
  markDirty();
  saveSession();
}

function showError(err) {
  statusEl.textContent = String(err);
  statusEl.className = 'status bad';
}

async function saveNative(as) {
  const tab = active;
  const text = view.state.doc.toString();
  const doc = tab.path && !as ? await fn.files.save(tab.path, text) : await fn.files.saveAs(fileName(), text);
  if (doc) useDoc(tab, doc);
}

function setupDesktop() {
  const files = fn.files;
  nameEl.hidden = true;
  $('save').firstChild.textContent = 'Save';
  $('save').title = 'Save the file (Ctrl+S). Shift-click to save as';
  $('open').title = 'Open a .fn file from disk';
  $('html').title = 'Export the compiled HTML';
  $('new').title = 'New tab (Ctrl+N or Ctrl+T)';
  $('open').title = 'Open .fn files from disk in new tabs (Ctrl+O)';
  $('open').addEventListener('click', () => files.open().then((docs) => docs.forEach(openDoc)).catch(showError));
  $('save').addEventListener('click', (e) => saveNative(e.shiftKey).catch(showError));
  $('html').addEventListener('click', () => standalone().then((html) => files.exportHtml(fileName().replace(/\.fn$/, '.html'), html)).catch(showError));
  $('pdf').title = 'Export a PDF set by Functor';
  $('pdf').addEventListener('click', () => files.exportPdf(fileName().replace(/\.fn$/, '.pdf'), view.state.doc.toString()).catch(showError));
  document.addEventListener('keydown', (e) => {
    const mod = e.metaKey || e.ctrlKey;
    const k = e.key.toLowerCase();
    let act = null;
    if (k === 'f5' && !mod) act = () => {};
    else if (e.ctrlKey && k === 'tab') act = () => cycle(e.shiftKey ? -1 : 1);
    else if (mod && (k === 'pagedown' || k === 'pageup')) act = () => cycle(k === 'pagedown' ? 1 : -1);
    else if (mod && !e.shiftKey && !e.altKey && /^[1-9]$/.test(k)) act = () => activate(k === '9' ? tabs[tabs.length - 1] : tabs[Number(k) - 1] ?? active);
    if (!act) return;
    e.preventDefault();
    act();
  });
  files.onMenu((id) => {
    if (id === 'new-tab') newTab();
    else if (id === 'close-tab') closeTab(active);
    else if (id === 'open') $('open').click();
    else if (id === 'next-tab') cycle(1);
    else if (id === 'prev-tab') cycle(-1);
  });
  files.onChange((doc) => {
    for (const tab of tabs.filter((t) => t.path === doc.path)) {
      if (!isDirty(tab)) useDoc(tab, doc);
    }
  });
  window.addEventListener('pagehide', saveSession);
}

function setupWeb() {
  nameEl.addEventListener('change', () => {
    active.name = fileName();
    nameEl.value = active.name;
    renderTabs();
    saveSession();
  });
  $('open').addEventListener('click', () => $('file').click());
  $('file').addEventListener('change', async (e) => {
    const f = e.target.files[0];
    if (!f) return;
    const text = await f.text();
    e.target.value = '';
    openText(f.name, text);
  });
  $('save').addEventListener('click', () => download(fileName(), view.state.doc.toString(), 'text/plain'));
  $('html').addEventListener('click', () => standalone().then((html) => download(fileName().replace(/\.fn$/, '.html'), html, 'text/html')).catch(showError));
  $('pdf').addEventListener('click', () => {
    try {
      download(fileName().replace(/\.fn$/, '.pdf'), fn.pdf(view.state.doc.toString()), 'application/pdf');
    } catch (e) {
      showError(e);
    }
  });
}

function openText(name, text) {
  const same = tabs.find((t) => t.name === name && textOf(t) === text);
  if (same) return activate(same);
  const blank = tabs.length === 1 && [BLANK, sample].includes(textOf(active));
  const tab = makeTab({ name, text });
  if (blank) {
    tabs = [tab];
    active = null;
    activate(tab);
  } else addTab(tab);
}

async function openShared() {
  const params = new URLSearchParams(location.search);
  if (params.has('shared') && 'caches' in window) {
    const cache = await caches.open('functor-share');
    for (const req of await cache.keys()) {
      const res = await cache.match(req);
      openText(decodeURIComponent(res.headers.get('x-name') || 'shared.fn'), await res.text());
      await cache.delete(req);
    }
  }
  if ('launchQueue' in window) {
    window.launchQueue.setConsumer(async (p) => {
      for (const h of p.files ?? []) {
        const f = await h.getFile();
        openText(f.name, await f.text());
      }
    });
  }
  if (params.has('shared') || params.has('mode')) history.replaceState(null, '', location.pathname);
}

function setupOffline() {
  if (import.meta.env.DEV || !('serviceWorker' in navigator)) return;
  navigator.serviceWorker.register('./sw.js').then(async (reg) => {
    await navigator.serviceWorker.ready;
    const urls = [new URL('./', document.baseURI).href, ...performance.getEntriesByType('resource').map((e) => e.name.split('#')[0])];
    (reg.active || navigator.serviceWorker.controller)?.postMessage({ type: 'cache', urls: [...new Set(urls)] });
  }).catch(() => {});
}

function setupFold() {
  const panes = document.querySelector('.panes');
  const asked = new URLSearchParams(location.search).get('mode');
  const saved = store.get(KEY_MODE);
  const small = matchMedia('(max-width: 760px), (pointer: coarse)').matches;
  const set = (mode) => {
    reading = mode === 'read';
    writing = mode === 'write';
    document.body.classList.toggle('reading', reading);
    document.body.classList.toggle('writing', writing);
    $('show-source').hidden = !reading;
    $('show-preview').hidden = !writing;
    nameEl.readOnly = reading;
    store.set(KEY_MODE, reading ? 'read' : writing ? 'write' : 'edit');
    if (reading) view.contentDOM.blur();
    else requestAnimationFrame(() => view.requestMeasure());
    if (!writing && !previewEl.hidden && flowStale && last) drawFlow();
    if (!writing) requestAnimationFrame(rebreak);
  };
  const split = () => {
    const pct = parseFloat(panes.style.getPropertyValue('--split'));
    if (!(pct > 15 && pct < 85)) panes.style.setProperty('--split', '50%');
    set('edit');
  };
  const want = asked || saved || (small ? 'read' : 'edit');
  set(want === 'read' || want === 'write' ? want : 'edit');
  $('fold-source').addEventListener('click', () => set('read'));
  $('fold-preview').addEventListener('click', () => set('write'));
  $('show-source').addEventListener('click', split);
  $('show-preview').addEventListener('click', split);
  rightEl.addEventListener('dblclick', (e) => { if (reading) e.stopPropagation(); }, true);
  return { set, split, get mode() { return reading ? 'read' : writing ? 'write' : 'edit'; } };
}

function download(name, text, type) {
  const url = URL.createObjectURL(new Blob([text], { type }));
  const a = document.createElement('a');
  a.href = url;
  a.download = name;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

function fileName() {
  const n = nameEl.value.trim() || 'untitled.fn';
  return n.endsWith('.fn') ? n : n + '.fn';
}

async function dataUrl(url) {
  const blob = await (await fetch(url)).blob();
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(r.result);
    r.onerror = () => reject(r.error);
    r.readAsDataURL(blob);
  });
}

async function fontFaces() {
  const faces = [['Functor LM', 'normal', 400, lmRegular], ['Functor LM', 'italic', 400, lmItalic], ['Functor LM', 'normal', 700, lmBold], ['Functor LM', 'italic', 700, lmBoldItalic], ['Functor LM Mono', 'normal', 400, lmMono]];
  const css = await Promise.all(faces.map(async ([family, style, weight, url]) => `@font-face{font-family:"${family}";font-style:${style};font-weight:${weight};font-display:block;src:url(${await dataUrl(url)}) format("woff2")}`));
  return css.join('');
}

async function standalone() {
  const fonts = await fontFaces().catch(() => '');
  const title = fileName().replace(/\.fn$/, '');
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>${title.replace(/[<&]/g, '')}</title><style>${fonts}${docCss}</style></head><body>${last ? last.html : ''}<script>${refsJs}functorRefs(document.body);</script></body></html>`;
}

function setupDivider(fold) {
  const div = $('divider');
  const panes = document.querySelector('.panes');
  const EDGE = 8;
  div.addEventListener('pointerdown', (e) => {
    div.setPointerCapture(e.pointerId);
    div.classList.add('dragging');
    let pct = parseFloat(panes.style.getPropertyValue('--split')) || 50;
    const before = pct;
    const move = (ev) => {
      const r = panes.getBoundingClientRect();
      const side = document.body.classList.contains('has-side-dock') ? $('dock-side').getBoundingClientRect().width : 0;
      pct = ((ev.clientX - r.left) / (r.width - side)) * 100;
      panes.style.setProperty('--split', Math.min(85, Math.max(15, pct)) + '%');
    };
    const up = () => {
      div.removeEventListener('pointermove', move);
      div.removeEventListener('pointerup', up);
      div.removeEventListener('pointercancel', up);
      div.classList.remove('dragging');
      if (pct < EDGE || pct > 100 - EDGE) {
        panes.style.setProperty('--split', before + '%');
        fold.set(pct < EDGE ? 'read' : 'write');
      }
    };
    div.addEventListener('pointermove', move);
    div.addEventListener('pointerup', up);
    div.addEventListener('pointercancel', up);
  });
}

function setupExportMenu() {
  const btn = $('export');
  const menu = $('export-menu');
  const toggle = (open) => {
    menu.hidden = !open;
    btn.setAttribute('aria-expanded', String(open));
    if (open) menu.querySelector('button:not([hidden])')?.focus();
  };
  btn.addEventListener('click', () => toggle(menu.hidden));
  menu.addEventListener('click', (e) => { if (e.target.closest('button')) toggle(false); });
  document.addEventListener('pointerdown', (e) => { if (!menu.hidden && !menu.contains(e.target) && !btn.contains(e.target)) toggle(false); });
  menu.addEventListener('keydown', (e) => {
    const items = [...menu.querySelectorAll('button')].filter((b) => b.offsetParent);
    const i = items.indexOf(document.activeElement);
    if (e.key === 'Escape') { toggle(false); btn.focus(); }
    else if (e.key === 'ArrowDown') items[(i + 1) % items.length]?.focus();
    else if (e.key === 'ArrowUp') items[(i - 1 + items.length) % items.length]?.focus();
    else return;
    e.preventDefault();
  });
}

function setupSpellLabel() {
  const label = $('spell-label');
  const draw = () => {
    label.textContent = speller.on ? LANGS[speller.lang]?.label ?? 'Spelling' : 'Spelling off';
  };
  speller.onChange(draw);
  draw();
}

function setupNotepad() {
  const btn = $('notepad');
  const set = (on) => {
    notepadMode.set(view, on, last);
    btn.setAttribute('aria-pressed', String(on));
    store.set(KEY_NOTEPAD, on ? '1' : '0');
  };
  btn.addEventListener('click', () => {
    set(!notepadMode.on);
    view.focus();
  });
  set(store.get(KEY_NOTEPAD) === '1');
}

function setupPalette(info, fold) {
  const mac = /Mac|iPhone|iPad/.test(navigator.platform);
  document.querySelectorAll('.kbd').forEach((k) => { if (!mac) k.textContent = k.textContent.replace('⌘', 'Ctrl+'); });
  const click = (id) => () => $(id).click();
  const edit = (cmd) => { view.focus(); cmd(view); };
  const pick = $('view');
  const writable = () => !reading;
  const native = () => fn.native && !fn.mobile;
  shortcuts = createShortcuts({
    store,
    commands: [
      { id: 'bold', group: 'Format', label: 'Bold', keys: ['Ctrl+B'], run: () => edit(toggleMark('**')), when: writable },
      { id: 'italic', group: 'Format', label: 'Italic', keys: ['Ctrl+I'], run: () => edit(toggleMark('*')), when: writable },
      { id: 'math', group: 'Format', label: 'Inline math', keys: ['Ctrl+M'], run: () => (notepadMode.on ? notepadMode.newMath(view) : edit(toggleMark('$'))), when: writable },
      { id: 'display', group: 'Format', label: 'Display math', keys: ['Ctrl+Shift+M'], run: () => (notepadMode.on ? notepadMode.newDisplay(view) : edit(toggleDisplayMath)), when: writable },
      { id: 'stamp', group: 'Format', label: 'Time and date', keys: ['F5'], run: () => edit(insertStamp), when: writable },
      { id: 'find', group: 'Edit', label: 'Find', keys: ['Ctrl+F'], run: () => edit(openSearchPanel), when: writable },
      { id: 'find-next', group: 'Edit', label: 'Find next', keys: ['F3'], run: () => edit(findNext), when: writable },
      { id: 'find-prev', group: 'Edit', label: 'Find previous', keys: ['Shift+F3'], run: () => edit(findPrevious), when: writable },
      { id: 'replace', group: 'Edit', label: 'Replace', keys: ['Ctrl+H'], run: () => edit(openReplace), when: writable },
      { id: 'goto', group: 'Edit', label: 'Go to line', keys: ['Ctrl+G'], run: () => edit(gotoLine), when: writable },
      { id: 'new', group: 'File', label: 'New tab', keys: ['Ctrl+N', 'Ctrl+T'], run: newTab, when: () => fn.native },
      { id: 'open', group: 'File', label: 'Open a file', keys: ['Ctrl+O'], run: click('open') },
      { id: 'save', group: 'File', label: 'Save', keys: ['Ctrl+S'], run: click('save'), when: writable },
      { id: 'save-as', group: 'File', label: 'Save as', keys: ['Ctrl+Shift+S'], run: () => saveNative(true).catch(showError), when: () => native() && !reading },
      { id: 'close', group: 'File', label: 'Close tab', keys: ['Ctrl+W'], run: () => closeTab(active), when: () => fn.native },
      { id: 'print', group: 'File', label: 'Print', keys: ['Ctrl+P'], run: click('print'), when: () => !fn.mobile },
      { id: 'palette', group: 'View', label: 'Search or run a command', keys: ['Ctrl+K'], run: () => (palette.isOpen ? palette.close() : palette.open()) },
      { id: 'notepad', group: 'View', label: 'Notepad mode', keys: ['Ctrl+E'], run: click('notepad'), when: writable },
      { id: 'math-quad', group: 'Math in Notepad mode', label: 'Put a quad space', keys: ['Tab'], run: () => notepadMode.act('quad'), when: () => notepadMode.editing },
      { id: 'math-next', group: 'Math in Notepad mode', label: 'Next empty box', keys: ['Ctrl+Right'], run: () => notepadMode.act('next'), when: () => notepadMode.editing },
      { id: 'math-prev', group: 'Math in Notepad mode', label: 'Previous empty box', keys: ['Ctrl+Left'], run: () => notepadMode.act('prev'), when: () => notepadMode.editing },
      { id: 'locate', group: 'View', label: 'Show the cursor in the preview', keys: ['Alt+Enter'], run: () => sync?.toPreview(), when: () => !reading && !writing },
    ],
    insert: (text) => {
      if (reading) fold.split();
      view.dispatch(view.state.replaceSelection(text), { scrollIntoView: true, userEvent: 'input' });
      view.focus();
    },
  });
  const k = (id) => shortcuts.label(id);
  const kbd = () => {
    for (const [el, id] of [['save', 'save'], ['print', 'print'], ['cmdk', 'palette']]) {
      const b = $(el)?.querySelector('.kbd');
      if (b) b.textContent = k(id);
    }
  };
  shortcuts.onChange(kbd);
  kbd();
  $('keys').addEventListener('click', () => shortcuts.open());
  const stdOn = fn.native && !fn.mobile;
  let stdNames = [];
  if (stdOn) fn.files.stdFiles().then((docs) => { stdNames = docs.map((d) => d.name); }).catch(() => {});
  const openStd = async (name) => {
    const docs = await fn.files.stdFiles();
    for (const d of docs.filter((d) => !name || d.name === name)) openDoc(d);
  };
  const resetStd = async () => {
    const docs = await fn.files.stdFiles(true);
    for (const d of docs) {
      const t = tabs.find((x) => x.path === d.path);
      if (t) useDoc(t, d);
    }
    schedule(view.state.doc.toString());
  };
  const exportStd = () => fn.files.exportWithStd(fileName(), view.state.doc.toString()).catch(showError);
  if (stdOn) {
    $('std').hidden = false;
    $('export-std').hidden = false;
    $('std').addEventListener('click', () => openStd('types.fn').catch(showError));
    $('export-std').addEventListener('click', exportStd);
  }
  const commands = () => [
    { group: 'File', label: 'New tab', keys: fn.native ? k('new') : '', run: newTab },
    { group: 'File', label: 'Open a file', keys: k('open'), run: click('open') },
    { group: 'File', label: fn.native ? 'Save' : 'Save .fn', keys: k('save'), run: click('save'), when: () => !reading },
    { group: 'File', label: 'Save as', keys: k('save-as'), run: () => saveNative(true).catch(showError), when: () => fn.native && !fn.mobile && !reading },
    { group: 'File', label: 'Close tab', keys: fn.native ? k('close') : '', run: () => closeTab(active) },
    { group: 'File', label: 'Next tab', run: () => cycle(1), when: () => tabs.length > 1 },
    { group: 'File', label: 'Previous tab', run: () => cycle(-1), when: () => tabs.length > 1 },
    { group: 'View', label: notepadMode.on ? 'Notepad mode off: show all the marks' : 'Notepad mode: hide the marks, show the math', keys: k('notepad'), run: click('notepad'), when: () => !reading },
    { group: 'Edit', label: 'Bold', keys: k('bold'), run: () => edit(toggleMark('**')), when: () => !reading },
    { group: 'Edit', label: 'Italic', keys: k('italic'), run: () => edit(toggleMark('*')), when: () => !reading },
    { group: 'Edit', label: 'Inline math', keys: k('math'), run: () => edit(toggleMark('$')), when: () => !reading },
    { group: 'Edit', label: 'Display math', keys: k('display'), run: () => edit(toggleDisplayMath), when: () => !reading },
    { group: 'Edit', label: 'Find', keys: k('find'), run: () => edit(openSearchPanel), when: () => !reading },
    { group: 'Edit', label: 'Replace', keys: k('replace'), run: () => edit(openReplace), when: () => !reading },
    { group: 'Edit', label: 'Go to line', keys: k('goto'), run: () => edit(gotoLine), when: () => !reading },
    { group: 'Edit', label: 'Time and date', keys: k('stamp'), run: () => edit(insertStamp), when: () => !reading },
    { group: 'Export', label: 'Export PDF', run: click('pdf') },
    { group: 'Export', label: 'Export HTML', run: click('html'), when: () => !reading },
    { group: 'Export', label: 'Print', keys: k('print'), run: click('print'), when: () => !fn.mobile },
    { group: 'Export', label: 'Export with my standard package', run: exportStd, when: () => stdOn && !reading },
    ...stdNames.map((n) => ({ group: 'Standard package', label: `Open ${n}`, run: () => openStd(n).catch(showError) })),
    { group: 'Standard package', label: 'Open all standard files', run: () => openStd().catch(showError), when: () => stdOn },
    { group: 'Standard package', label: 'Reset the standard package to the default', run: () => resetStd().catch(showError), when: () => stdOn },
    { group: 'View', label: 'Show pages, like the PDF', run: () => { pick.value = 'pages'; pick.dispatchEvent(new Event('change')); }, when: () => pick.value !== 'pages' },
    { group: 'View', label: 'Show one long page (flow)', run: () => { pick.value = 'flow'; pick.dispatchEvent(new Event('change')); }, when: () => pick.value !== 'flow' },
    { group: 'View', label: $('dark').getAttribute('aria-pressed') === 'true' ? 'Light page' : 'Dark page', run: click('dark') },
    { group: 'View', label: 'Hide the source', run: () => fold.set('read'), when: () => fold.mode !== 'read' },
    { group: 'View', label: 'Hide the preview', run: () => fold.set('write'), when: () => fold.mode !== 'write' },
    { group: 'View', label: 'Show source and preview', run: fold.split, when: () => fold.mode !== 'edit' },
    { group: 'View', label: 'Show the cursor in the preview', keys: k('locate'), run: () => sync?.toPreview(), when: () => !reading && !writing },
    { group: 'Panels', label: 'Show the Symbol panel', run: () => dock.show('symbol') },
    { group: 'Panels', label: 'Show the Problems panel', run: () => dock.show('problems') },
    { group: 'Text', label: speller.on ? 'Turn spelling off' : 'Turn spelling on', run: () => speller.setOn(!speller.on) },
    ...Object.entries(LANGS).filter(([k]) => k !== speller.lang).map(([k, v]) => ({ group: 'Text', label: `Dictionary: ${v.label}`, run: () => speller.setLang(k) })),
    { group: 'Help', label: 'Keyboard shortcuts', run: () => shortcuts.open() },
    { group: 'Help', label: 'Language reference', run: () => window.open('https://eleadlau-commits.github.io/Functor/reference/', '_blank', 'noopener') },
  ];
  palette = createPalette({
    commands,
    symbols: info.names,
    ops: info.ops,
    glyph: (name) => fn.glyph(name),
    insert: (name) => {
      if (reading) fold.split();
      const r = view.state.selection.main;
      view.dispatch({ changes: { from: r.from, to: r.to, insert: name }, selection: { anchor: r.from + name.length } });
      view.focus();
    },
  });
  $('cmdk').addEventListener('click', () => palette.open());
}

async function main() {
  fn = isDesktop ? await loadNative() : await loadFunctor(new URL('functor.wasm', document.baseURI).href);
  document.body.classList.toggle('mobile', !!fn.mobile);
  dock = await createDock({
    store,
    docks: { bottom: $('dock-bottom'), side: $('dock-side') },
    toggles: { problems: $('show-problems'), symbol: $('show-symbol') },
    onJump: (line, col, fix) => view && jumpTo(line, col, fix),
    onNote: showError,
  });
  inspect = createInspector(fn, (t, svg) => dock.update('symbol', { t, svg: svg || previewGlyph(t), fix: fixFor(t) }));
  const info = await fn.symbols();
  notepadMode.init({ glyph: (r) => fn.glyph(r), render: (src, display) => fn.mathEdit(src, display), doc: (text) => fn.mathDoc(text), names: info.names.map((n) => n.name) });
  extensions = [
    basicSetup,
    keymap.of([indentWithTab]),
    functorLanguage,
    functorHighlight,
    functorCompletion(fn, info),
    functorLinter(() => last),
    spellCheck(),
    jumpMark,
    notepad,
    EditorView.lineWrapping,
    EditorView.updateListener.of((u) => {
      if (u.docChanged) schedule(u.state.doc.toString());
      else if (u.selectionSet) {
        inspectCursor(u.state);
        sync?.mark();
      }
    }),
  ];
  const session = readSession();
  tabs = fn.native ? await restoreNative(session) : restoreWeb(session);
  if (!tabs.length) tabs.push(fn.native && !fn.mobile ? makeTab({ name: 'untitled.fn', text: EMPTY }) : makeTab({ name: 'sample.fn', text: sample }));
  const first = tabs[Math.min(Math.max(session?.active ?? 0, 0), tabs.length - 1)];
  view = new EditorView({ parent: $('editor'), state: first.state });
  const fold = setupFold();
  flowSync = createSync(view, previewEl);
  pageSync = createSync(view, $('pages'));
  sync = flowSync;
  pages = createPages($('pages'), fn, () => requestAnimationFrame(() => pageSync.mark()));
  $('locate').addEventListener('click', () => sync.toPreview());
  activate(first);
  if (fn.native) {
    const opened = await fn.files.initial(!session).catch(() => null);
    if (opened) openDoc(opened);
  }
  $('new').addEventListener('click', newTab);
  if (fn.native) setupDesktop();
  else {
    setupWeb();
    await openShared().catch(showError);
    setupOffline();
  }
  $('print').addEventListener('click', () => window.print());
  spellPanel($('spell'));
  setupSpellLabel();
  setupNotepad();
  setupExportMenu();
  setupPalette(info, fold);
  window.functorRefs(previewEl);
  const dark = $('dark');
  const setDark = (on) => {
    previewEl.classList.toggle('fn-dark', on);
    dark.setAttribute('aria-pressed', String(on));
    store.set(KEY_DARK, on ? '1' : '0');
  };
  setDark(store.get(KEY_DARK) === '1');
  dark.addEventListener('click', () => setDark(!previewEl.classList.contains('fn-dark')));
  const viewPick = $('view');
  const setPaged = (on) => {
    previewEl.hidden = on;
    if (!on && flowStale && last) {
      drawFlow();
      rebreak();
    }
    rightEl.classList.toggle('paged', on);
    viewPick.value = on ? 'pages' : 'flow';
    sync = on ? pageSync : flowSync;
    store.set(KEY_PAGED, on ? '1' : '0');
    pages.show(on);
  };
  viewPick.addEventListener('change', () => setPaged(viewPick.value === 'pages'));
  setPaged(store.get(KEY_PAGED) === '1');
  setupDivider(fold);
}

main().catch((err) => {
  statusEl.textContent = `The compiler did not load: ${err.message}`;
  statusEl.className = 'status bad';
});
