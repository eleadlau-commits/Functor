import { StateField, StateEffect, RangeSetBuilder, Prec, EditorState } from '@codemirror/state';
import { EditorView, Decoration, WidgetType, hoverTooltip, keymap, ViewPlugin } from '@codemirror/view';
import { undo, redo } from '@codemirror/commands';
import { createField, staticMath, setNames, setDocNames } from './mathfield.js';

const refresh = StateEffect.define();
const startEdit = StateEffect.define();
const stopEdit = StateEffect.define();
const drawn = new Map();
let envKey = null;
let ready = Promise.resolve();
let wake = null;
let enabled = false;
let glyph = () => '';
let render = null;
let setDoc = () => {};
let current = null;


function envOf(text) {
  return (text.match(/^[ \t]*(sym|object|type|set|let|use)\b.*$/gm) || []).join('\n');
}

function syncDoc(view) {
  const text = view.state.doc.toString();
  const k = envOf(text);
  if (k === envKey) return false;
  envKey = k;
  drawn.clear();
  ready = Promise.resolve(setDoc(text)).catch(() => {});
  return true;
}

function drawMath(src, display) {
  const key = (display ? 'D' : 'I') + src;
  if (drawn.has(key)) return drawn.get(key);
  if (!render) return '';
  drawn.set(key, '');
  const keep = (out) => {
    if (drawn.size > 3000) drawn.clear();
    drawn.set(key, out?.svg || '');
    return out?.svg || '';
  };
  let sync = null;
  try {
    sync = render(src, display);
  } catch {}
  if (sync && typeof sync.then !== 'function') return keep(sync);
  ready.then(() => render(src, display)).then((out) => {
    keep(out);
    wake?.();
  }, () => {});
  return '';
}

class MathWidget extends WidgetType {
  constructor(m, svg, chosen) {
    super();
    this.chosen = !!chosen;
    this.svg = svg;
    this.display = m.display;
    this.label = m.label;
    this.src = m.src.trim();
  }
  eq(o) {
    return o.svg === this.svg && o.display === this.display && o.label === this.label && o.src === this.src && o.chosen === this.chosen;
  }
  toDOM(view) {
    const el = document.createElement(this.display ? 'div' : 'span');
    el.className = (this.display ? 'cm-np-display' : 'cm-np-math') + (this.chosen ? ' cm-np-chosen' : '') + (this.src ? '' : ' cm-np-void');
    if (!this.src) el.appendChild(document.createElement('i'));
    else if (this.svg) el.innerHTML = this.svg;
    else el.appendChild(staticMath(this.src, this.display, render));
    if (!this.src) el.firstChild.className = 'cm-np-box';
    const tip = document.createElement('span');
    tip.className = 'cm-np-src';
    tip.textContent = this.src;
    el.appendChild(tip);
    if (this.label) {
      const tag = document.createElement('span');
      tag.className = 'cm-np-label';
      tag.textContent = this.label;
      el.appendChild(tag);
    }
    el.addEventListener('mousedown', (e) => {
      if (e.button !== 0 || e.shiftKey) return;
      const pos = view.posAtDOM(el);
      const all = mathsOf(view.state);
      const m = all.find((x) => x.from === pos) || all.find((x) => x.from <= pos && x.to >= pos);
      if (!m) return;
      e.preventDefault();
      e.stopPropagation();
      begin(view, m, false);
    });
    return el;
  }
  ignoreEvent(e) {
    return e.type === 'mousedown';
  }
}

class EditWidget extends WidgetType {
  constructor(session) {
    super();
    this.session = session;
  }
  eq(o) {
    return o.session.field === this.session.field;
  }
  toDOM() {
    return this.session.field.el;
  }
  ignoreEvent() {
    return true;
  }
}

class Bullet extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const el = document.createElement('span');
    el.className = 'cm-np-bullet';
    el.textContent = '• ';
    return el;
  }
}

const hide = Decoration.replace({});
const bold = Decoration.mark({ class: 'cm-np-bold' });
const italic = Decoration.mark({ class: 'cm-np-italic' });
const code = Decoration.mark({ class: 'cm-np-code' });
const heads = [1, 2, 3, 4, 5, 6].map((n) => Decoration.line({ class: `cm-np-h cm-np-h${n}` }));
const bullet = Decoration.replace({ widget: new Bullet() });

function close(text, at, mark) {
  let i = text.indexOf(mark, at);
  while (i > 0 && text[i - 1] === '\\') i = text.indexOf(mark, i + 1);
  return i;
}

function scanInline(text, base, from, to, out, maths) {
  let i = from;
  while (i < to) {
    const c = text[i];
    if (c === '\\') {
      i += 2;
      continue;
    }
    if (c === '`') {
      const e = text.indexOf('`', i + 1);
      if (e > i && e < to) {
        const a = base + i;
        const b = base + e + 1;
        out.push([a, a + 1, hide], [a + 1, b - 1, code], [b - 1, b, hide]);
        i = e + 1;
        continue;
      }
    }
    if (c === '$') {
      const e = close(text, i + 1, '$');
      if (e > i + 1 && e < to) {
        maths.push({ from: base + i, to: base + e + 1, cfrom: base + i + 1, cto: base + e, display: false, src: text.slice(i + 1, e), label: '' });
        i = e + 1;
        continue;
      }
    }
    if (c === '*' && text.startsWith('****', i)) {
      out.push([base + i, base + i + 2, hide], [base + i + 2, base + i + 4, hide]);
      i += 4;
      continue;
    }
    if (c === '*' && text[i + 1] === '*') {
      const e = close(text, i + 2, '**');
      if (e > i + 2 && e < to) {
        const a = base + i;
        const b = base + e + 2;
        out.push([a + 2, b - 2, bold], [a, a + 2, hide], [b - 2, b, hide]);
        scanInline(text, base, i + 2, e, out, maths);
        i = e + 2;
        continue;
      }
    }
    if (c === '*' && text[i + 1] !== ' ') {
      let e = close(text, i + 1, '*');
      while (e > 0 && text[e + 1] === '*') e = close(text, e + 2, '*');
      if (e > i + 1 && e < to) {
        const a = base + i;
        const b = base + e + 1;
        out.push([a + 1, b - 1, italic], [a, a + 1, hide], [b - 1, b, hide]);
        scanInline(text, base, i + 1, e, out, maths);
        i = e + 1;
        continue;
      }
    }
    i++;
  }
}

const scans = new WeakMap();

function scan(doc) {
  if (scans.has(doc)) return scans.get(doc);
  const out = [];
  const maths = [];
  let front = false;
  let fence = false;
  for (let n = 1; n <= doc.lines; n++) {
    const line = doc.line(n);
    const text = line.text;
    if (n === 1 && /^---\s*$/.test(text)) {
      front = true;
      continue;
    }
    if (front) {
      if (/^---\s*$/.test(text)) front = false;
      continue;
    }
    if (/^\s*```/.test(text)) {
      fence = !fence;
      continue;
    }
    if (fence) continue;
    const open = /^\s*\$\$/.exec(text);
    if (open) {
      const start = line;
      let body = text.slice(open[0].length);
      let end = null;
      let tail = '';
      let cto = 0;
      const same = body.indexOf('$$');
      if (same >= 0) {
        tail = body.slice(same + 2);
        body = body.slice(0, same);
        end = line;
        cto = line.from + open[0].length + same;
      } else {
        const lines = [body];
        for (let m = n + 1; m <= doc.lines; m++) {
          const l = doc.line(m);
          const k = l.text.indexOf('$$');
          if (k >= 0) {
            lines.push(l.text.slice(0, k));
            tail = l.text.slice(k + 2);
            end = l;
            cto = l.from + k;
            break;
          }
          lines.push(l.text);
        }
        body = lines.join('\n');
      }
      if (!end) break;
      n = end.number;
      maths.push({ from: start.from, to: end.to, cfrom: start.from + open[0].length, cto, display: true, src: body, label: tail.trim() });
      continue;
    }
    const head = /^(#{1,6}) +/.exec(text);
    if (head) {
      out.push([line.from, line.from, heads[head[1].length - 1]]);
      out.push([line.from, line.from + head[0].length, hide]);
      const lab = /\s*\{#[^}]*\}\s*$/.exec(text);
      if (lab) out.push([line.from + lab.index, line.to, hide]);
      scanInline(text, line.from, head[0].length, lab ? lab.index : text.length, out, maths);
      continue;
    }
    const item = /^(\s*)[-*] (?=\S)/.exec(text);
    if (item) out.push([line.from + item[1].length, line.from + item[0].length, bullet]);
    scanInline(text, line.from, item ? item[0].length : 0, text.length, out, maths);
  }
  const r = { out, maths };
  scans.set(doc, r);
  return r;
}

function mathsOf(state) {
  return scan(state.doc).maths;
}

function chosenOf(state) {
  const r = state.selection.main;
  if (r.empty || state.selection.ranges.length > 1) return null;
  return scan(state.doc).maths.find((m) => m.from === r.from && m.to === r.to) || null;
}

function build(state, session) {
  if (!enabled) return Decoration.none;
  const { out, maths } = scan(state.doc);
  const chosen = chosenOf(state);
  const all = out.slice();
  for (const m of maths) {
    const block = m.display;
    if (session && session.from === m.from) {
      all.push([m.from, m.to, Decoration.replace({ widget: new EditWidget(session), block })]);
      continue;
    }
    const svg = drawMath(m.src.trim(), m.display);
    all.push([m.from, m.to, Decoration.replace({ widget: new MathWidget(m, svg, chosen === m), block })]);
  }
  all.sort((x, y) => x[0] - y[0] || (x[2].startSide ?? 0) - (y[2].startSide ?? 0) || x[1] - y[1]);
  const b = new RangeSetBuilder();
  let last = -1;
  for (const [from, to, d] of all) {
    if (d.point && from < last) continue;
    b.add(from, to, d);
    if (d.point && to > from) last = to;
  }
  return b.finish();
}

const field = StateField.define({
  create: (state) => ({ deco: build(state, null), session: null }),
  update(v, tr) {
    let session = v.session;
    if (session && tr.docChanged) {
      session = {
        ...session,
        from: tr.changes.mapPos(session.from, -1),
        to: tr.changes.mapPos(session.to, 1),
        cfrom: tr.changes.mapPos(session.cfrom, -1),
        cto: tr.changes.mapPos(session.cto, 1),
      };
    }
    let again = tr.docChanged || (tr.selection && chosenOf(tr.startState) !== chosenOf(tr.state));
    for (const e of tr.effects) {
      if (e.is(startEdit)) {
        session = e.value;
        again = true;
      } else if (e.is(stopEdit)) {
        session = null;
        again = true;
      } else if (e.is(refresh)) again = true;
    }
    if (!again) return v;
    return { deco: build(tr.state, session), session };
  },
  provide: (f) => EditorView.decorations.from(f, (v) => v.deco),
});

function begin(view, m, atStart) {
  if (view.state.field(field).session) finish(view, 'after');
  setDocNames(view.state.doc.toString());
  setDoc(view.state.doc.toString());
  const raw = view.state.sliceDoc(m.cfrom, m.cto);
  const lead = m.display ? (/^[ \t]*\n/.exec(raw)?.[0] ?? (raw.startsWith(' ') ? ' ' : '')) : '';
  const trail = m.display ? (/\n[ \t]*$/.exec(raw)?.[0] ?? (raw.endsWith(' ') ? ' ' : '')) : '';
  const fieldObj = createField({
    src: raw,
    display: m.display,
    glyph,
    render,
    onChange(src) {
      const s = view.state.field(field).session;
      if (!s || s.field !== fieldObj) return;
      const body = m.display ? lead + (src || ' ') + trail : src || ' ';
      view.dispatch({ changes: { from: s.cfrom, to: s.cto, insert: body }, userEvent: 'input.math' });
    },
    onExit(dir, cmd) {
      if (view.state.field(field).session?.field === fieldObj) finish(view, dir, cmd);
    },
  });
  if (m.label) {
    const tag = document.createElement('span');
    tag.className = 'cm-np-label';
    tag.textContent = m.label;
    fieldObj.el.appendChild(tag);
  }
  const session = { from: m.from, to: m.to, cfrom: m.cfrom, cto: m.cto, display: m.display, field: fieldObj };
  current = fieldObj;
  view.dispatch({ effects: startEdit.of(session), selection: { anchor: m.from } });
  fieldObj.focus(atStart);
}

function finish(view, dir, cmd) {
  const s = view.state.field(field).session;
  current = null;
  if (!s) return;
  if (dir === 'display' && !s.display) {
    const line = view.state.doc.lineAt(s.from);
    const before = view.state.sliceDoc(line.from, s.from).trim() ? '\n' : '';
    const after = view.state.sliceDoc(s.to, line.to).trim() ? '\n' : '';
    view.dispatch({ changes: { from: s.from, to: s.to, insert: `${before}$$\n \n$$${after}` }, effects: stopEdit.of(null) });
    const pos = s.from + before.length;
    const m = mathsOf(view.state).find((x) => x.from === pos);
    if (m) begin(view, m, true);
    return;
  }
  const changes = [];
  let at = dir === 'before' || dir === 'up' ? s.from : s.to;
  if (dir === 'remove') {
    let from = s.from;
    let to = s.to;
    if (s.display) {
      from = view.state.doc.lineAt(from).from;
      to = Math.min(view.state.doc.lineAt(to).to + 1, view.state.doc.length);
    }
    changes.push({ from, to });
    at = from;
  }
  view.dispatch({ changes, effects: stopEdit.of(null), selection: { anchor: at } });
  if (dir !== 'blur') view.focus();
  if ((dir === 'down' || dir === 'up') && !changes.length) {
    const line = view.state.doc.lineAt(at);
    if (dir === 'down' && line.number < view.state.doc.lines) view.dispatch({ selection: { anchor: view.state.doc.line(line.number + 1).from } });
    if (dir === 'up' && line.number > 1) view.dispatch({ selection: { anchor: view.state.doc.line(line.number - 1).to } });
  }
  if (cmd === 'undo') undo(view);
  if (cmd === 'redo') redo(view);
}

function hidden(state, pos, before) {
  let hit = null;
  state.field(field).deco.between(Math.max(0, pos - 1), pos + 1, (from, to, d) => {
    if (d.point && from < to && (before ? to === pos : from === pos)) hit = { from, to };
  });
  return hit;
}

function mathAt(state, pos, side) {
  return mathsOf(state).find((m) => (side < 0 ? m.to === pos : m.from === pos));
}

function caretOnly(view) {
  const r = view.state.selection.main;
  return enabled && r.empty && view.state.selection.ranges.length === 1 ? r.head : null;
}

function enterOn(side, find) {
  return (view) => {
    const p = caretOnly(view);
    if (p === null) return false;
    const m = find(view.state, p);
    if (!m) return false;
    begin(view, m, side);
    return true;
  };
}

const keys = Prec.highest(
  keymap.of([
    { key: 'ArrowRight', run: enterOn(true, (s, p) => mathAt(s, p, 1)) },
    { key: 'ArrowLeft', run: enterOn(false, (s, p) => mathAt(s, p, -1)) },
    {
      key: 'ArrowDown',
      run: enterOn(true, (s, p) => {
        const line = s.doc.lineAt(p);
        return line.number < s.doc.lines && mathsOf(s).find((x) => x.display && x.from === line.to + 1);
      }),
    },
    {
      key: 'ArrowUp',
      run: enterOn(false, (s, p) => {
        const line = s.doc.lineAt(p);
        return line.number > 1 && mathsOf(s).find((x) => x.display && x.to === line.from - 1);
      }),
    },
    {
      key: 'Backspace',
      run(view) {
        if (!enabled) return false;
        const c = chosenOf(view.state);
        if (c) return unwrap(view, c);
        const p = caretOnly(view);
        if (p === null || p === 0) return false;
        const line = view.state.doc.lineAt(p);
        const m = mathAt(view.state, p, -1) || (p === line.from ? mathsOf(view.state).find((x) => x.display && x.to === p - 1) : null);
        if (m) return choose(view, m);
        const h = hidden(view.state, p, true);
        if (!h) return false;
        if (/^\s*$/.test(view.state.sliceDoc(line.from, h.from))) {
          view.dispatch({ changes: { from: h.from, to: h.to }, userEvent: 'delete' });
          return true;
        }
        view.dispatch({ changes: { from: h.from - 1, to: h.from }, userEvent: 'delete.backward' });
        return true;
      },
    },
    {
      key: 'Delete',
      run(view) {
        if (!enabled) return false;
        const c = chosenOf(view.state);
        if (c) return unwrap(view, c);
        const p = caretOnly(view);
        if (p === null) return false;
        const line = view.state.doc.lineAt(p);
        const m = mathAt(view.state, p, 1) || (p === line.to ? mathsOf(view.state).find((x) => x.display && x.from === p + 1) : null);
        if (m) return choose(view, m);
        const h = hidden(view.state, p, false);
        if (!h || h.to >= view.state.doc.length) return false;
        view.dispatch({ changes: { from: h.to, to: h.to + 1 }, userEvent: 'delete.forward' });
        return true;
      },
    },
  ]),
);

function choose(view, m) {
  view.dispatch({ selection: { anchor: m.from, head: m.to }, scrollIntoView: true });
  return true;
}

function unwrap(view, m) {
  const text = view.state.sliceDoc(m.cfrom, m.cto).trim();
  view.dispatch({ changes: { from: m.from, to: m.to, insert: text }, selection: { anchor: m.from, head: m.from + text.length }, userEvent: 'delete.unwrap' });
  return true;
}

const whole = EditorState.transactionFilter.of((tr) => {
  if (!enabled || !tr.docChanged || tr.isUserEvent('input.math') || tr.isUserEvent('delete.unwrap')) return tr;
  if (tr.effects.some((e) => e.is(startEdit) || e.is(stopEdit))) return tr;
  const maths = scan(tr.startState.doc).maths;
  let grow = false;
  const out = [];
  tr.changes.iterChanges((a, b, _x, _y, ins) => {
    for (const m of maths) {
      if (a < m.to && b > m.from && (a > m.from || b < m.to)) {
        a = Math.min(a, m.from);
        b = Math.max(b, m.to);
        grow = true;
      }
    }
    out.push({ from: a, to: b, insert: ins });
  });
  if (!grow) return tr;
  return { changes: out, selection: { anchor: out[0].from + out[0].insert.length }, userEvent: 'delete' };
});

function newMath(view, from, to) {
  const body = view.state.sliceDoc(from, to).trim() || ' ';
  view.dispatch({ changes: { from, to, insert: `$${body}$` }, selection: { anchor: from + 1 }, userEvent: 'input.type' });
  const m = mathsOf(view.state).find((x) => x.from === from);
  if (m) begin(view, m, false);
}

function newDisplay(view, from, to) {
  const doc = view.state.doc;
  const body = view.state.sliceDoc(from, to).trim() || ' ';
  const before = view.state.sliceDoc(doc.lineAt(from).from, from).trim() ? '\n' : '';
  const after = view.state.sliceDoc(to, doc.lineAt(to).to).trim() ? '\n' : '';
  view.dispatch({ changes: { from, to, insert: `${before}$$\n${body}\n$$${after}` }, userEvent: 'input.type' });
  const at = from + before.length;
  const m = mathsOf(view.state).find((x) => x.from === at);
  if (m) begin(view, m, false);
}

const dollar = EditorView.inputHandler.of((view, from, to, text) => {
  if (!enabled || text !== '$') return false;
  newMath(view, from, to);
  return true;
});

const inside = ViewPlugin.fromClass(
  class {
    update(u) {
      if (!enabled || !u.selectionSet || u.state.field(field).session) return;
      const p = caretOnly(u.view);
      if (p === null) return;
      const m = mathsOf(u.state).find((x) => x.from < p && x.to > p);
      if (m) requestAnimationFrame(() => !u.view.state.field(field).session && begin(u.view, m, false));
    }
  },
);

const picked = hoverTooltip(
  (view, pos) => {
    if (!enabled) return null;
    const r = view.state.selection.ranges.find((x) => !x.empty && x.from <= pos && x.to >= pos);
    if (!r) return null;
    return {
      pos: r.from,
      end: r.to,
      above: true,
      create() {
        const dom = document.createElement('div');
        dom.className = 'cm-np-picked';
        dom.textContent = view.state.sliceDoc(r.from, r.to);
        return { dom };
      },
    };
  },
  { hoverTime: 250 },
);

export const notepad = [field, keys, dollar, inside, picked, whole];

let later = 0;

function hook(view) {
  wake = () => {
    if (!later) later = requestAnimationFrame(() => {
      later = 0;
      view.dispatch({ effects: refresh.of(null) });
    });
  };
  return syncDoc(view);
}

export const notepadMode = {
  get on() {
    return enabled;
  },
  get editing() {
    return !!current && document.activeElement === current.el;
  },
  newMath(view) {
    const r = view.state.selection.main;
    newMath(view, r.from, r.to);
  },
  newDisplay(view) {
    const r = view.state.selection.main;
    newDisplay(view, r.from, r.to);
  },
  act(name) {
    current?.act(name);
  },
  leave(view) {
    if (view.state.field(field).session) finish(view, 'blur');
  },
  init(opts) {
    glyph = opts.glyph;
    render = opts.render;
    setDoc = opts.doc;
    setNames(opts.names);
  },
  set(view, on, out) {
    if (!on && view.state.field(field).session) finish(view, 'after');
    enabled = on;
    view.dom.parentElement?.classList.toggle('cm-notepad', on);
    if (on) hook(view);
    view.dispatch({ effects: refresh.of(null) });
  },
  feed(view) {
    if (enabled && hook(view)) view.dispatch({ effects: refresh.of(null) });
  },
  redraw(view) {
    if (current) current = null;
    view.dom.parentElement?.classList.toggle('cm-notepad', enabled);
    view.dispatch({ effects: refresh.of(null) });
  },
};
