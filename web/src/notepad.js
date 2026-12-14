import { StateField, StateEffect, RangeSetBuilder } from '@codemirror/state';
import { EditorView, Decoration, WidgetType, hoverTooltip } from '@codemirror/view';

const refresh = StateEffect.define();
const svgs = new Map();
const seen = new Map();
let enabled = false;

export const mathKey = (src) => src.replace(/\s+/g, ' ').trim();

function harvest(html) {
  const t = document.createElement('template');
  t.innerHTML = html;
  const walk = document.createTreeWalker(t.content, NodeFilter.SHOW_ELEMENT | NodeFilter.SHOW_TEXT);
  const out = [];
  let cur = null;
  let gap = false;
  let n = walk.nextNode();
  while (n) {
    let skip = false;
    if (n.nodeType === 1 && n.matches('svg.fn-math')) {
      skip = true;
      if (n.hasAttribute('aria-label')) {
        cur = [n.getAttribute('aria-label'), n.outerHTML];
        out.push(cur);
      } else if (cur) cur[1] += (gap ? ' ' : '') + n.outerHTML;
      gap = false;
    } else if (n.nodeType === 3) {
      if (n.textContent.trim()) cur = null;
      else gap = true;
    }
    n = skip ? walk.nextSibling() || nextOut(walk) : walk.nextNode();
  }
  return out;
}

function nextOut(walk) {
  while (walk.parentNode()) {
    const s = walk.nextSibling();
    if (s) return s;
  }
  return null;
}

export function feedMath(out) {
  if (!enabled || !out) return false;
  const parts = out.parts || [{ key: 'all', html: out.html }];
  let changed = false;
  for (const p of parts) {
    if (!p.html) continue;
    let list = seen.get(p.key);
    if (!list || list.html !== p.html) {
      list = { html: p.html, math: harvest(p.html) };
      seen.set(p.key, list);
    }
    for (const [k, svg] of list.math) {
      const key = mathKey(k);
      if (svgs.get(key) !== svg) {
        svgs.set(key, svg);
        changed = true;
      }
    }
  }
  if (seen.size > 4000) seen.clear();
  return changed;
}

class MathWidget extends WidgetType {
  constructor(svg, display, label, src) {
    super();
    this.svg = svg;
    this.display = display;
    this.label = label;
    this.src = src;
  }
  eq(o) {
    return o.svg === this.svg && o.display === this.display && o.label === this.label && o.src === this.src;
  }
  toDOM() {
    const el = document.createElement(this.display ? 'div' : 'span');
    el.className = this.display ? 'cm-np-display' : 'cm-np-math';
    el.innerHTML = this.svg;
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
    return el;
  }
  ignoreEvent() {
    return false;
  }
}

class LiveWidget extends WidgetType {
  constructor(svg, display) {
    super();
    this.svg = svg;
    this.display = display;
  }
  eq(o) {
    return o.svg === this.svg && o.display === this.display;
  }
  toDOM() {
    const el = document.createElement(this.display ? 'div' : 'span');
    el.className = this.display ? 'cm-np-live cm-np-live-display' : 'cm-np-live';
    const card = document.createElement('span');
    card.className = 'cm-np-card';
    card.innerHTML = this.svg;
    el.appendChild(card);
    return el;
  }
  ignoreEvent() {
    return true;
  }
}

let live = '';

function liveSvg(src) {
  const svg = svgs.get(mathKey(src));
  if (svg) live = svg;
  return live;
}

class Bullet extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const el = document.createElement('span');
    el.className = 'cm-np-bullet';
    el.textContent = '•';
    return el;
  }
}

const hide = Decoration.replace({});
const bold = Decoration.mark({ class: 'cm-np-bold' });
const italic = Decoration.mark({ class: 'cm-np-italic' });
const code = Decoration.mark({ class: 'cm-np-code' });
const raw = Decoration.mark({ class: 'cm-np-raw' });
const heads = [1, 2, 3, 4, 5, 6].map((n) => Decoration.line({ class: `cm-np-h cm-np-h${n}` }));
const bullet = Decoration.replace({ widget: new Bullet() });

function touched(sel, from, to) {
  return sel.ranges.some((r) => (r.empty ? r.from >= from && r.from <= to : r.from >= from && r.to <= to));
}

function close(text, at, mark) {
  let i = text.indexOf(mark, at);
  while (i > 0 && text[i - 1] === '\\') i = text.indexOf(mark, i + 1);
  return i;
}

function inline(out, sel, text, base, from, to) {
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
        if (touched(sel, a, b)) out.push([a, b, raw]);
        else {
          out.push([a, a + 1, hide], [a + 1, b - 1, code], [b - 1, b, hide]);
        }
        i = e + 1;
        continue;
      }
    }
    if (c === '$') {
      const e = close(text, i + 1, '$');
      if (e > i + 1 && e < to) {
        const a = base + i;
        const b = base + e + 1;
        const svg = svgs.get(mathKey(text.slice(i + 1, e)));
        if (svg && !touched(sel, a, b)) out.push([a, b, Decoration.replace({ widget: new MathWidget(svg, false, '', text.slice(i + 1, e).trim()) })]);
        else {
          out.push([a, b, raw]);
          const now = touched(sel, a, b) && liveSvg(text.slice(i + 1, e));
          if (now) out.push([a, a, Decoration.widget({ widget: new LiveWidget(now, false), side: -1 })]);
        }
        i = e + 1;
        continue;
      }
    }
    if (c === '*' && text[i + 1] === '*') {
      const e = close(text, i + 2, '**');
      if (e > i + 2 && e < to) {
        const a = base + i;
        const b = base + e + 2;
        out.push([a + 2, b - 2, bold]);
        if (!touched(sel, a, b)) out.push([a, a + 2, hide], [b - 2, b, hide]);
        inline(out, sel, text, base, i + 2, e);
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
        out.push([a + 1, b - 1, italic]);
        if (!touched(sel, a, b)) out.push([a, a + 1, hide], [b - 1, b, hide]);
        inline(out, sel, text, base, i + 1, e);
        i = e + 1;
        continue;
      }
    }
    i++;
  }
}

function build(state) {
  if (!enabled) return Decoration.none;
  const doc = state.doc;
  const sel = state.selection;
  const out = [];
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
      const same = body.indexOf('$$');
      if (same >= 0) {
        tail = body.slice(same + 2);
        body = body.slice(0, same);
        end = line;
      } else {
        const lines = [body];
        for (let m = n + 1; m <= doc.lines; m++) {
          const l = doc.line(m);
          const k = l.text.indexOf('$$');
          if (k >= 0) {
            lines.push(l.text.slice(0, k));
            tail = l.text.slice(k + 2);
            end = l;
            break;
          }
          lines.push(l.text);
        }
        body = lines.join('\n');
      }
      if (!end) break;
      n = end.number;
      const svg = svgs.get(mathKey(body));
      if (svg && !touched(sel, start.from, end.to)) {
        out.push([start.from, end.to, Decoration.replace({ widget: new MathWidget(svg, true, tail.trim(), body.trim()), block: true })]);
      } else {
        out.push([start.from, end.to, raw]);
        const now = touched(sel, start.from, end.to) && liveSvg(body);
        if (now) out.push([end.to, end.to, Decoration.widget({ widget: new LiveWidget(now, true), side: 1, block: true })]);
      }
      continue;
    }
    const here = touched(sel, line.from, line.to);
    const head = /^(#{1,6}) +/.exec(text);
    if (head) {
      out.push([line.from, line.from, heads[head[1].length - 1]]);
      if (!here) out.push([line.from, line.from + head[0].length, hide]);
      const lab = /\s*\{#[^}]*\}\s*$/.exec(text);
      if (lab && !here) out.push([line.from + lab.index, line.to, hide]);
      inline(out, sel, text, line.from, head[0].length, lab ? lab.index : text.length);
      continue;
    }
    const item = /^(\s*)[-*] (?=\S)/.exec(text);
    if (item && !here) out.push([line.from + item[1].length, line.from + item[1].length + 1, bullet]);
    inline(out, sel, text, line.from, item ? item[0].length : 0, text.length);
  }
  out.sort((x, y) => x[0] - y[0] || (x[2].startSide ?? 0) - (y[2].startSide ?? 0) || x[1] - y[1]);
  const b = new RangeSetBuilder();
  for (const [from, to, d] of out) b.add(from, to, d);
  return b.finish();
}

const field = StateField.define({
  create: build,
  update(deco, tr) {
    if (tr.docChanged || tr.selection || tr.effects.some((e) => e.is(refresh))) return build(tr.state);
    return deco;
  },
  provide: (f) => EditorView.decorations.from(f),
});

const pairs = EditorView.inputHandler.of((view, from, to, text) => {
  if (!enabled || text !== '$' || from !== to) return false;
  const next = view.state.doc.sliceString(from, from + 1);
  if (next === '$') {
    view.dispatch({ selection: { anchor: from + 1 }, userEvent: 'input' });
    return true;
  }
  if (next && !/\s|[.,;:!?)]/.test(next)) return false;
  view.dispatch({ changes: { from, insert: '$$' }, selection: { anchor: from + 1 }, userEvent: 'input.type' });
  return true;
});

const picked = hoverTooltip((view, pos) => {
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
}, { hoverTime: 250 });

export const notepad = [field, pairs, picked];

export const notepadMode = {
  get on() {
    return enabled;
  },
  set(view, on, out) {
    enabled = on;
    view.dom.parentElement?.classList.toggle('cm-notepad', on);
    if (on) feedMath(out);
    view.dispatch({ effects: refresh.of(null) });
  },
  feed(view, out) {
    if (feedMath(out)) view.dispatch({ effects: refresh.of(null) });
  },
  redraw(view) {
    view.dom.parentElement?.classList.toggle('cm-notepad', enabled);
    view.dispatch({ effects: refresh.of(null) });
  },
};
