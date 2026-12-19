import { EditorState, Facet, StateEffect, StateField, RangeSetBuilder } from "@codemirror/state";
import { EditorView, Decoration, WidgetType, keymap, ViewPlugin } from "@codemirror/view";
import { history, defaultKeymap, historyKeymap } from "@codemirror/commands";
import { core, defLines } from "./core.js";
import { MathField } from "./mathfield.js";

const drawCache = new Map();
let drawGen = 0;

export function redrawAll(views) {
  drawCache.clear();
  drawGen++;
  for (const v of views) if (v) v.dispatch({ effects: setEdit.of(v.state.field(editField, false) ?? null) });
}

function drawn(src, display, defs) {
  const k = defs + "\u0000" + display + "\u0000" + src;
  let v = drawCache.get(k);
  if (!v) {
    core.setDefs(defs);
    v = core.draw(src, display);
    if (drawCache.size > 2000) drawCache.clear();
    drawCache.set(k, v);
  }
  return v;
}

class MathWidget extends WidgetType {
  constructor(src, display, defs, from, to, kind) {
    super();
    Object.assign(this, { src, display, defs, from, to, kind, gen: drawGen });
  }
  eq(o) {
    return o.src === this.src && o.display === this.display && o.defs === this.defs && o.kind === this.kind && o.gen === this.gen;
  }
  toDOM() {
    const el = document.createElement("span");
    el.className = this.display ? "np-math np-display" : "np-math";
    const d = drawn(this.src.trim(), this.display, this.defs);
    el.innerHTML = this.src.trim() ? d.svg : `<span class="np-empty"></span>`;
    if (d.errors.length) {
      el.classList.add("np-bad");
      el.title = d.errors.join("\n");
    } else el.title = this.src;
    el.dataset.from = this.from;
    return el;
  }
  ignoreEvent() {
    return false;
  }
}

class EditWidget extends WidgetType {
  constructor(id, open) {
    super();
    this.id = id;
    this.open = open;
  }
  eq(o) {
    return o.id === this.id;
  }
  toDOM() {
    const el = document.createElement("span");
    el.className = this.open.display ? "np-edit np-display" : "np-edit";
    queueMicrotask(() => this.open.mount(el));
    return el;
  }
  ignoreEvent() {
    return true;
  }
}

class Tag extends WidgetType {
  constructor(text, cls) {
    super();
    this.text = text;
    this.cls = cls;
  }
  eq(o) {
    return o.text === this.text && o.cls === this.cls;
  }
  toDOM() {
    const el = document.createElement("span");
    el.className = this.cls;
    el.textContent = this.text;
    return el;
  }
}

const setEdit = StateEffect.define();
const editField = StateField.define({
  create: () => null,
  update(v, tr) {
    for (const e of tr.effects) if (e.is(setEdit)) return e.value;
    if (v && tr.docChanged) return { ...v, from: tr.changes.mapPos(v.from), to: tr.changes.mapPos(v.to, 1) };
    return v;
  },
});

const BLOCK_NAMES = { theorem: 1, lemma: 1, corollary: 1, proposition: 1, definition: 1, example: 1, remark: 1, proof: 1, note: 1, figure: 1, quote: 1 };
const cap = s => s.charAt(0).toUpperCase() + s.slice(1);
const hide = Decoration.replace({});

export const plainMode = Facet.define({ combine: v => v.some(Boolean) });

function scan(state) {
  if (state.facet(plainMode)) return scanPlain(state);
  const text = state.doc.toString();
  const defs = defLines(text);
  const edit = state.field(editField);
  const deco = [];
  const add = (from, to, d) => deco.push({ from, to, d });
  const lines = state.doc.lines;
  let inFront = false;
  let display = false;
  for (let n = 1; n <= lines; n++) {
    const line = state.doc.line(n);
    const t = line.text;
    const lead = t.length - t.trimStart().length;
    const tt = t.trim();
    const s = line.from + lead;
    if (n === 1 && tt === "---") {
      inFront = true;
      add(line.from, line.from, Decoration.line({ class: "np-gone" }));
      continue;
    }
    if (inFront) {
      if (tt === "---") {
        inFront = false;
        add(line.from, line.from, Decoration.line({ class: "np-gone" }));
        continue;
      }
      const m = /^(title|author|date):\s*/.exec(tt);
      if (m) {
        add(line.from, line.from, Decoration.line({ class: "np-" + m[1] }));
        add(s, s + m[0].length, hide);
      } else add(line.from, line.from, Decoration.line({ class: "np-meta" }));
      continue;
    }
    if (tt.startsWith("$$")) {
      const rest = tt.slice(2);
      const close = rest.indexOf("$$");
      if (close >= 0 && rest.trim().length > 2 - 2 && !display && tt.length > 2) {
        const inner = rest.slice(0, close);
        const from = s + 2;
        const to = from + close;
        add(line.from, line.from, Decoration.line({ class: "np-dline" }));
        mathDeco(add, edit, inner, true, defs, s, s + 2 + close + 2, from, to, "one");
        tailLabel(add, rest.slice(close + 2), s + 2 + close + 2);
        continue;
      }
      display = !display;
      add(line.from, line.from, Decoration.line({ class: "np-gone" }));
      if (!display) tailLabel(add, rest, s + 2, true);
      else if (line.to > s + 2) add(s + 2, line.to, hide);
      if (line.to > line.from) add(line.from, display ? s + 2 : s + 2, hide);
      continue;
    }
    if (display) {
      if (tt) {
        add(line.from, line.from, Decoration.line({ class: "np-dline" }));
        mathDeco(add, edit, tt, true, defs, s, s + tt.length, s, s + tt.length, "row");
      }
      continue;
    }
    if (/^(sym|type|let) /.test(tt) || (/^\[[^@\]]+\]: /.test(tt))) {
      add(line.from, line.from, Decoration.line({ class: "np-def" }));
      continue;
    }
    const h = /^(#{1,6}) /.exec(tt);
    if (h) {
      add(line.from, line.from, Decoration.line({ class: "np-h np-h" + h[1].length }));
      add(s, s + h[0].length, hide);
      inline(add, edit, t, line.from, defs, s + h[0].length, true);
      continue;
    }
    if (tt.startsWith(":::")) {
      const body = tt.slice(3).trim();
      if (!body) {
        add(line.from, line.from, Decoration.line({ class: "np-blk-end" }));
        add(s, s + 3, Decoration.replace({ widget: new Tag("", "np-endmark") }));
        continue;
      }
      const lm = /\s*\{#[\w:.\-]+\}\s*$/.exec(body);
      const head = lm ? body.slice(0, lm.index) : body;
      const sp = head.indexOf(" ");
      const kind = sp < 0 ? head : head.slice(0, sp);
      const title = sp < 0 ? "" : head.slice(sp + 1).trim();
      add(line.from, line.from, Decoration.line({ class: "np-blk-head np-k-" + kind + (BLOCK_NAMES[kind] ? "" : " np-bad") }));
      const label = kind === "proof" ? "Proof" : cap(kind);
      add(s, line.to, Decoration.replace({ widget: new Tag(title ? `${label} (${title}).` : `${label}.`, "np-blk-title") }));
      continue;
    }
    const li = /^(- |\d+\. )/.exec(tt);
    if (li) {
      add(line.from, line.from, Decoration.line({ class: "np-li" }));
      if (li[1] === "- ") add(s, s + 2, Decoration.replace({ widget: new Tag("•", "np-bullet") }));
    }
    const q = /^> ?/.exec(tt);
    if (q) {
      add(line.from, line.from, Decoration.line({ class: "np-quote" }));
      add(s, s + q[0].length, hide);
    }
    if (/^!\[/.test(tt)) add(line.from, line.from, Decoration.line({ class: "np-fig" }));
    if (tt.startsWith("|")) add(line.from, line.from, Decoration.line({ class: "np-table" }));
    inline(add, edit, t, line.from, defs, s, false);
  }
  deco.sort((a, b) => a.from - b.from || startSide(a.d) - startSide(b.d));
  const b = new RangeSetBuilder();
  let last = -1;
  for (const x of deco) {
    const repl = x.d.spec.widget !== undefined || x.d === hide;
    if (repl) {
      if (x.from < last) continue;
      last = Math.max(last, x.to);
    }
    b.add(x.from, x.to, x.d);
  }
  return b.finish();
}

function scanPlain(state) {
  const defs = defLines(state.doc.toString());
  const edit = state.field(editField);
  const deco = [];
  const add = (from, to, d) => deco.push({ from, to, d });
  let display = false;
  for (let n = 1; n <= state.doc.lines; n++) {
    const line = state.doc.line(n);
    const t = line.text;
    const tt = t.trim();
    const s = line.from + t.length - t.trimStart().length;
    if (tt.startsWith("$$")) {
      const rest = tt.slice(2);
      const close = rest.indexOf("$$");
      if (close >= 0 && !display && tt.length > 2) {
        mathDeco(add, edit, rest.slice(0, close), true, defs, s, s + close + 4, s + 2, s + 2 + close, "one");
        continue;
      }
      display = !display;
      continue;
    }
    if (display) {
      if (tt) mathDeco(add, edit, tt, true, defs, s, s + tt.length, s, s + tt.length, "row");
      continue;
    }
    if (/^(sym|type|let) /.test(tt)) continue;
    for (let i = 0; i < t.length; i++) {
      if (t[i] === "\\") {
        i++;
        continue;
      }
      if (t[i] !== "$") continue;
      const end = t.indexOf("$", i + 1);
      if (end < 0) break;
      mathDeco(add, edit, t.slice(i + 1, end), false, defs, line.from + i, line.from + end + 1, line.from + i + 1, line.from + end, "inline");
      i = end;
    }
  }
  deco.sort((a, b) => a.from - b.from);
  const b = new RangeSetBuilder();
  for (const x of deco) b.add(x.from, x.to, x.d);
  return b.finish();
}

function startSide(d) {
  return d.startSide ?? 0;
}

function tailLabel(add, rest, at, hideAll) {
  const m = /\{#([\w:.\-]+)\}/.exec(rest);
  if (m) {
    const from = at + m.index;
    add(at, from, hide);
    add(from, from + m[0].length, Decoration.replace({ widget: new Tag(m[1], "np-label") }));
  } else if (hideAll && rest.length) add(at, at + rest.length, hide);
}

function mathDeco(add, edit, src, display, defs, from, to, srcFrom, srcTo, kind) {
  if (edit && edit.from === from && edit.to === to) {
    add(from, to, Decoration.replace({ widget: new EditWidget(edit.id, edit) }));
    return;
  }
  add(from, to, Decoration.replace({ widget: new MathWidget(src, display, defs, from, to, kind) }));
}

function inline(add, edit, t, base, defs, start, heading) {
  let i = start - base;
  let bold = -1;
  let ital = -1;
  while (i < t.length) {
    const c = t[i];
    if (c === "\\" && i + 1 < t.length) {
      add(base + i, base + i + 1, hide);
      i += 2;
      continue;
    }
    if (c === "$") {
      const end = t.indexOf("$", i + 1);
      if (end > i) {
        mathDeco(add, edit, t.slice(i + 1, end), false, defs, base + i, base + end + 1, base + i + 1, base + end, "inline");
        i = end + 1;
        continue;
      }
    }
    if (c === "`") {
      const end = t.indexOf("`", i + 1);
      if (end > i) {
        add(base + i, base + i + 1, hide);
        add(base + i + 1, base + end, Decoration.mark({ class: "np-code" }));
        add(base + end, base + end + 1, hide);
        i = end + 1;
        continue;
      }
    }
    if (t.startsWith("**", i)) {
      if (bold < 0) bold = i;
      else {
        add(base + bold, base + bold + 2, hide);
        add(base + bold + 2, base + i, Decoration.mark({ class: "np-b" }));
        add(base + i, base + i + 2, hide);
        bold = -1;
      }
      i += 2;
      continue;
    }
    if (c === "*") {
      if (ital < 0) ital = i;
      else {
        add(base + ital, base + ital + 1, hide);
        add(base + ital + 1, base + i, Decoration.mark({ class: "np-i" }));
        add(base + i, base + i + 1, hide);
        ital = -1;
      }
      i += 1;
      continue;
    }
    if (c === "@" && /[A-Za-z0-9]/.test(t[i + 1] || "") && !/[A-Za-z0-9]/.test(t[i - 1] || "")) {
      let j = i + 1;
      while (j < t.length && /[\w:.\-]/.test(t[j])) j++;
      while (j > i + 1 && t[j - 1] === ".") j--;
      add(base + i, base + j, Decoration.mark({ class: "np-ref" }));
      i = j;
      continue;
    }
    if (c === "^" && t[i + 1] === "[") {
      let depth = 0;
      let j = i + 1;
      for (; j < t.length; j++) {
        if (t[j] === "[") depth++;
        else if (t[j] === "]" && --depth === 0) break;
      }
      if (j < t.length) {
        add(base + i, base + i + 2, Decoration.replace({ widget: new Tag("note: ", "np-note") }));
        add(base + i + 2, base + j, Decoration.mark({ class: "np-note" }));
        add(base + j, base + j + 1, hide);
        i += 2;
        continue;
      }
    }
    if (heading && c === "{" && /^\{#[\w:.\-]+\}\s*$/.test(t.slice(i))) {
      tailLabel(add, t.slice(i), base + i, true);
      break;
    }
    if (c === "{") {
      const end = t.indexOf("}", i);
      if (end > i && /^\{\w+\}$/.test(t.slice(i, end + 1))) {
        add(base + i, base + end + 1, Decoration.mark({ class: "np-let" }));
        i = end + 1;
        continue;
      }
    }
    i++;
  }
}

const decoField = StateField.define({
  create: s => scan(s),
  update(v, tr) {
    if (tr.docChanged || tr.effects.some(e => e.is(setEdit))) return scan(tr.state);
    return v;
  },
  provide: f => [EditorView.decorations.from(f), EditorView.atomicRanges.of(v => v.state.field(f))],
});

function mathAt(view, pos, side) {
  let hit = null;
  view.state.field(decoField).between(pos - 1, pos + 1, (from, to, d) => {
    const w = d.spec.widget;
    if (w instanceof MathWidget && (side > 0 ? from === pos : to === pos)) hit = w;
  });
  return hit;
}

let editId = 0;

export function openMath(view, w, atEnd) {
  const id = ++editId;
  const state = view.state;
  const src = w.src;
  const open = {
    id,
    from: w.from,
    to: w.to,
    display: w.display,
    kind: w.kind,
    mount(el) {
      new MathField(el, {
        src: src.trim(),
        display: w.display,
        defs: w.defs,
        live: false,
        onExit(text, dir) {
          const cur = view.state.field(editField);
          if (!cur || cur.id !== id) return;
          const changes = [];
          let pos = cur.to;
          if (text !== null) {
            const { from, to } = cur;
            const old = view.state.doc.sliceString(from, to);
            let rep = old;
            if (w.kind === "inline") rep = text.trim() ? `$${text}$` : "";
            else if (w.kind === "one") rep = `$$ ${text} $$`;
            else rep = text;
            if (rep !== old) changes.push({ from, to, insert: rep });
            pos = dir < 0 ? from : from + rep.length;
          }
          view.dispatch({ changes, effects: setEdit.of(null), selection: { anchor: pos } });
          view.focus();
        },
      });
      if (!atEnd) core.key("Home");
      if (atEnd) core.key("End");
    },
  };
  void state;
  view.dispatch({ effects: setEdit.of(open) });
}

function insertMath(view, display) {
  const { from, to } = view.state.selection.main;
  const sel = view.state.doc.sliceString(from, to);
  const line = view.state.doc.lineAt(from);
  let insert;
  let at;
  if (display) {
    const pre = from === line.from ? "" : "\n";
    insert = `${pre}$$ ${sel || "()"} $$\n`;
    at = from + pre.length;
  } else {
    insert = `$${sel || "()"}$`;
    at = from;
  }
  view.dispatch({ changes: { from, to, insert } });
  const w = mathAt(view, at, 1);
  if (w) openMath(view, w, true);
  return true;
}

export function notepadExtensions(onSave) {
  return [
    history(),
    editField,
    decoField,
    EditorView.lineWrapping,
    keymap.of([
      { key: "Mod-m", run: v => insertMath(v, false) },
      { key: "Mod-Shift-m", run: v => insertMath(v, true) },
      { key: "Mod-b", run: v => wrap(v, "**") },
      { key: "Mod-i", run: v => wrap(v, "*") },
      {
        key: "$",
        run: v => {
          const { from, to } = v.state.selection.main;
          if (from !== to) return insertMath(v, false);
          v.dispatch({ changes: { from, insert: "$()$" } });
          const w = mathAt(v, from, 1);
          if (w) openMath(v, w, true);
          return true;
        },
      },
      {
        key: "ArrowRight",
        run: v => {
          const p = v.state.selection.main;
          if (!p.empty) return false;
          const w = mathAt(v, p.head, 1);
          if (!w) return false;
          openMath(v, w, false);
          return true;
        },
      },
      {
        key: "ArrowLeft",
        run: v => {
          const p = v.state.selection.main;
          if (!p.empty) return false;
          const w = mathAt(v, p.head, -1);
          if (!w) return false;
          openMath(v, w, true);
          return true;
        },
      },
      ...defaultKeymap,
      ...historyKeymap,
    ]),
    EditorView.domEventHandlers({
      mousedown(e, view) {
        const m = e.target.closest(".np-math");
        if (!m) return false;
        e.preventDefault();
        const pos = +m.dataset.from;
        const w = mathAt(view, pos, 1);
        if (w) openMath(view, w, true);
        return true;
      },
    }),
    ViewPlugin.fromClass(class {}),
  ];
}

function wrap(view, mark) {
  const { from, to } = view.state.selection.main;
  view.dispatch({
    changes: [
      { from, insert: mark },
      { from: to, insert: mark },
    ],
    selection: { anchor: from + mark.length, head: to + mark.length },
  });
  return true;
}

export function newNotepad(parent, doc, onChange, plain = false) {
  const view = new EditorView({
    parent,
    state: EditorState.create({
      doc,
      extensions: [plainMode.of(plain), notepadExtensions(), EditorView.editorAttributes.of({ class: plain ? "np-plain" : "np-writer" }), EditorView.updateListener.of(u => u.docChanged && onChange(u)), EditorView.contentAttributes.of({ spellcheck: "true", "aria-label": plain ? "Notepad" : "Writer" })],
    }),
  });
  return view;
}
