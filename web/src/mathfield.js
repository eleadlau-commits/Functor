const TOKEN = /\s+|"[^"]*"?|[A-Za-z][A-Za-z0-9]*(?:\.[A-Za-z0-9]+)*\.?|\d+(?:\.\d+)?|[^]/g;
const BIN = new Set(['+', '-', '*']);
const REL = new Set(['=', '<', '>']);
const SHOW = { '-': '−', '*': '·', "'": '′' };
const STRUCT = new Set(['frac', 'sqrt', 'sup', 'sub']);
const SPACES = { neg: -0.083, thin: 0.167, med: 0.222, thick: 0.278, quad: 1, qquad: 2 };

export const block = (items = []) => ({ items });

function tokens(src) {
  return src.match(TOKEN) || [];
}

export function parse(src) {
  const t = tokens(src).filter((x) => !/^[ \t]+$/.test(x));
  let k = 0;
  const peek = () => t[k];
  function group(stops) {
    const b = block();
    let depth = 0;
    while (k < t.length) {
      const x = t[k];
      if (depth === 0 && stops.includes(x)) break;
      k++;
      const call = { 'fr.': 'frac', 'rt.': 'sqrt' }[x];
      if (call && peek() === '(') {
        k++;
        const a = group([',', ')']);
        let c = block();
        if (call === 'frac' && peek() === ',') {
          k++;
          c = group([')']);
        }
        if (peek() === ')') k++;
        b.items.push(call === 'frac' ? { t: 'frac', a, b: c } : { t: 'sqrt', a });
      } else if (x === '^' || x === '_') {
        let a;
        if (peek() === '(') {
          k++;
          a = group([')']);
          if (peek() === ')') k++;
        } else if (peek() !== undefined && peek() !== '\n') {
          a = block([atom(t[k++])]);
        } else a = block();
        b.items.push({ t: x === '^' ? 'sup' : 'sub', a });
      } else {
        if (x === '(') depth++;
        if (x === ')') depth--;
        b.items.push(atom(x));
      }
    }
    return b;
  }
  return group([]);
}

function atom(x) {
  if (x[0] === '"') return { t: 'q', s: x };
  if (/^[A-Za-z]/.test(x)) return { t: 'w', s: x, src: true };
  if (/^\d/.test(x)) return { t: 'n', s: x };
  return { t: 'c', s: x };
}

const known = { names: new Set(), extra: new Set() };

export function setNames(list) {
  known.names = new Set(list);
}

export function setDocNames(text) {
  known.extra = new Set();
  for (const m of text.matchAll(/^\s*sym\s+([A-Za-z][A-Za-z0-9]*)/gm)) known.extra.add(m[1]);
  for (const m of text.matchAll(/^\s*object\s+[\w.]+\s*:\s*(.+)$/gm)) m[1].split(/[\s,]+/).forEach((n) => n && known.extra.add(n));
}

function word(s) {
  if (s.length === 1 || known.extra.has(s.split('.')[0]) || known.names.has(s.split('.')[0]) || s.includes('.')) return s;
  return [...s].join(' ');
}

const bad = new Set();
let kept = '';

function single(b) {
  return b.items.length === 1 && ['w', 'n', 'c', 'q'].includes(b.items[0].t) && b.items[0].s !== '\n';
}

export function serialize(b, map, base = 0) {
  let out = '';
  let prev = null;
  for (const it of b.items) {
    if (it.t === 'sup' || it.t === 'sub') {
      const start = base + out.length;
      const one = single(it.a);
      const inner = serialize(it.a, map, start + (one ? 1 : 2));
      const s = (it.t === 'sup' ? '^' : '_') + (one ? inner : `(${inner})`);
      map?.set(it, { s: start, e: start + s.length });
      out += s;
      prev = 'script';
      continue;
    }
    const kind = it.t === 'frac' || it.t === 'sqrt' ? 'w' : it.t;
    const c = kind === 'c' ? it.s : '';
    let gap = out && prev !== 'open' && prev !== 'nl';
    if (kind === 'c' && [')', ',', ';', "'", '!', '\n'].includes(c)) gap = false;
    if (kind === 'c' && c === '(' && (prev === 'w' || prev === 'close' || prev === 'script')) gap = false;
    if (kind === 'n' && prev === 'n') gap = !it.glue;
    const start = base + out.length + (gap ? 1 : 0);
    let s;
    if (it.t === 'frac') {
      const a = serialize(it.a, map, start + 4);
      s = `fr.(${a}, ${serialize(it.b, map, start + 6 + a.length)})`;
    } else if (it.t === 'sqrt') {
      s = `rt.(${serialize(it.a, map, start + 4)})`;
    } else if (it.t === 'w') {
      s = it.src ? it.s : bad.has(it.s) ? `"${it.s}"` : word(it.s);
    } else s = it.s;
    map?.set(it, { s: start, e: start + s.length });
    out += (gap ? ' ' : '') + s;
    prev = c === '(' ? 'open' : c === ')' ? 'close' : c === '\n' ? 'nl' : kind;
  }
  map?.set(b, { s: base, e: base + out.length });
  return out;
}

const isScript = (it) => !!it && (it.t === 'sup' || it.t === 'sub');

function blocksOf(it) {
  if (it.t === 'frac') return [it.a, it.b];
  if (STRUCT.has(it.t)) return [it.a];
  return [];
}

function walk(b, f, parent = null) {
  f(b, parent);
  b.items.forEach((it, i) => blocksOf(it).forEach((c) => walk(c, f, { block: b, index: i, item: it })));
}

function parentOf(root, target) {
  let found = null;
  walk(root, (b, p) => {
    if (b === target) found = p;
  });
  return found;
}

function order(root) {
  const list = [];
  walk(root, (b) => list.push(b));
  return list;
}

function boxOf(svg) {
  const m = /viewBox="([-\d.]+) ([-\d.]+) ([-\d.]+) ([-\d.]+)"/.exec(svg || '');
  return m ? m.slice(1).map(Number) : [0, 0, 1, 1];
}

export function createField({ src, display, glyph, render, onChange, onExit }) {
  const root = parse(src.trim());
  let caret = { block: root, i: root.items.length };
  let join = false;
  let pick = null;
  let anchor = null;
  let drag = false;
  let waiting = null;
  const el = document.createElement(display ? 'div' : 'span');
  el.className = display ? 'mf mf-display cm-np-display' : 'mf cm-np-math';
  el.tabIndex = 0;
  el.setAttribute('role', 'math');
  const art = document.createElement('span');
  art.className = 'mf-art';
  const layer = document.createElement('span');
  layer.className = 'mf-layer';
  el.append(art, layer);
  const cache = new Map();
  let map = new Map();
  let shown = { src: null, svg: '', marks: [], box: [0, 0, 1, 1] };
  let asked = null;
  let seq = 0;

  function changed() {
    draw();
    onChange(serialize(root));
  }

  function check(s) {
    if (cache.has(s)) return;
    cache.set(s, null);
    const keep = (svg) => {
      cache.set(s, svg || '');
      if (!svg) {
        bad.add(s);
        if (el.isConnected) {
          draw();
          onChange(serialize(root));
        }
      }
    };
    const got = glyph(s);
    if (got && typeof got.then === 'function') got.then(keep, () => cache.set(s, ''));
    else {
      cache.set(s, got || '');
      if (!got) bad.add(s);
    }
  }

  function names(b) {
    for (const it of b.items) {
      if (it.t === 'w' && it.s.includes('.') && !it.s.endsWith('.') && !it.src) check(it.s);
      blocksOf(it).forEach(names);
    }
  }

  function path(slot) {
    const list = [{ block: slot.block, lo: slot.i, hi: slot.i }];
    let b = slot.block;
    for (let p = parentOf(root, b); p; p = parentOf(root, p.block)) {
      list.push({ block: p.block, lo: p.index, hi: p.index + 1 });
      b = p.block;
    }
    return list;
  }

  function lift(a, z) {
    const pa = path(a);
    const pz = path(z);
    for (const x of pa) {
      const y = pz.find((q) => q.block === x.block);
      if (y) {
        const lo = Math.min(x.lo, y.lo);
        const hi = Math.max(x.hi, y.hi);
        return lo === hi ? null : { block: x.block, a: lo, b: hi };
      }
    }
    return null;
  }

  function extend(move) {
    if (!anchor || !pick) anchor = { ...caret };
    join = false;
    move();
    pick = lift(anchor, caret);
    if (!pick) anchor = null;
    paint();
  }

  function picked() {
    if (!pick) return '';
    return serialize(block(pick.block.items.slice(Math.min(pick.a, pick.b), Math.max(pick.a, pick.b))));
  }

  function cut() {
    const lo = Math.min(pick.a, pick.b);
    pick.block.items.splice(lo, Math.abs(pick.a - pick.b));
    caret = { block: pick.block, i: lo };
    pick = null;
    anchor = null;
  }

  function split() {
    walk(root, (b) => {
      for (let i = b.items.length - 1; i >= 0; i--) {
        const it = b.items[i];
        const num = it.t === 'n' && it.s.length > 1;
        if (!num && (it.t !== 'w' || it.src || it.s.length < 2 || it.s.includes('.') || word(it.s) === it.s)) continue;
        if (join && caret.block === b && caret.i === i + 1) continue;
        const parts = [...it.s].map((c, k) => (num ? { t: 'n', s: c, glue: k > 0 || !!it.glue } : { t: 'w', s: c }));
        b.items.splice(i, 1, ...parts);
        if (caret.block === b && caret.i > i) caret.i += parts.length - 1;
        if (anchor && anchor.block === b && anchor.i > i) anchor.i += parts.length - 1;
      }
    });
  }

  function draw() {
    split();
    names(root);
    map = new Map();
    const text = serialize(root, map);
    if (text === shown.src) return paint();
    if (text === asked) return;
    asked = text;
    const n = ++seq;
    const take = (out) => {
      if (n !== seq) return;
      asked = null;
      shown = { src: text, svg: out.svg, marks: out.marks, box: boxOf(out.svg) };
      art.innerHTML = out.svg;
      paint();
    };
    const got = render(text, display);
    if (got && typeof got.then === 'function') got.then(take, () => {});
    else take(got);
  }

  function tall(m, x) {
    const top = Math.min(m.y, m.b - 750 * m.k);
    const bot = Math.max(m.y + m.h, m.b + 250 * m.k);
    return { x, y: top, h: bot - top };
  }

  function inside(r) {
    return shown.marks.filter((m) => m.s >= r.s && m.e <= r.e && !(m.s === m.e && (m.s === r.e && r.s !== r.e)));
  }

  function around(r) {
    let best = null;
    for (const m of shown.marks) if (m.s <= r.s && m.e >= r.e && (m.s < r.s || m.e > r.e) && (!best || m.e - m.s < best.e - best.s)) best = m;
    return best;
  }

  function leftOf(it) {
    const r = map.get(it);
    if (!r) return null;
    const list = inside(r);
    if (list.length) {
      const m = list.reduce((a, b) => (b.x < a.x ? b : a));
      return tall(m, m.x);
    }
    const m = around(r);
    if (m && m.s === r.s) return tall(m, m.x);
    if (m && it.t === 'n') return tall(m, m.x + (m.w * (r.s - m.s)) / (m.e - m.s));
    return null;
  }

  function rightOf(it, b, i) {
    const r = map.get(it);
    if (!r) return null;
    const script = it.t === 'sup' || it.t === 'sub';
    const next = b.items[i + 1];
    if (script && !(next && (next.t === 'sup' || next.t === 'sub'))) {
      const m = around(r);
      if (m && m.e === r.e) return tall(m, m.x + m.w);
    }
    const list = inside(r);
    if (list.length) {
      const m = list.reduce((a, c) => (c.x + c.w > a.x + a.w ? c : a));
      return tall(m, m.x + m.w);
    }
    const m = around(r);
    if (m && m.e === r.e) return tall(m, m.x + m.w);
    if (m && it.t === 'n') return tall(m, m.x + (m.w * (r.e - m.s)) / (m.e - m.s));
    return null;
  }

  function hole(b) {
    const r = map.get(b);
    if (!r) return null;
    let best = null;
    for (const m of shown.marks) if (m.hole && m.s <= r.s && m.e >= r.s && (!best || m.e - m.s < best.e - best.s)) best = m;
    return best;
  }

  function across(b, i) {
    if (!b.items.length) {
      const m = hole(b);
      if (m) return tall(m, m.x + m.w / 2);
    }
    if (i > 0) {
      const p = rightOf(b.items[i - 1], b, i - 1);
      if (p) return p;
    }
    if (i < b.items.length) {
      const p = leftOf(b.items[i]);
      if (p) return p;
    }
    if (i > 0 && i === b.items.length) {
      for (let k = i - 1; k >= 0; k--) {
        const p = rightOf(b.items[k], b, k);
        if (p) return p;
      }
    }
    for (let k = i; k < b.items.length; k++) {
      const p = leftOf(b.items[k]);
      if (p) return p;
    }
    const [x, y, , h] = shown.box;
    return { x: b === root && i === 0 ? x : shown.box[0] + shown.box[2], y, h };
  }

  function line(b) {
    if (!b.items.length) {
      const m = hole(b);
      if (m) return m;
    }
    for (const it of b.items) {
      const r = map.get(it);
      if (!r) continue;
      const own = shown.marks.find((m) => m.s === r.s && m.e === r.e);
      const m = own || around(r);
      if (m) return m;
    }
    return null;
  }

  function spot(b, i) {
    const p = across(b, i);
    const m = line(b);
    if (!m) return p;
    const top = m.b - 760 * m.k;
    return { x: p.x, y: top, h: 1020 * m.k };
  }

  function scale() {
    const svg = art.querySelector('svg');
    if (!svg) return null;
    const r = svg.getBoundingClientRect();
    const o = el.getBoundingClientRect();
    const [bx, by, bw, bh] = shown.box;
    const k = r.width / bw;
    return { k, at: (x, y) => [r.left - o.left + (x - bx) * k, r.top - o.top + (y - by) * k], r, o };
  }

  function put(cls, x, y, w, h) {
    const d = document.createElement('span');
    d.className = cls;
    d.style.left = `${x}px`;
    d.style.top = `${y}px`;
    d.style.width = `${w}px`;
    d.style.height = `${h}px`;
    layer.appendChild(d);
  }

  function paint() {
    layer.textContent = '';
    el.classList.toggle('mf-void', !root.items.length);
    if (!el.isConnected) return;
    if (!root.items.length) {
      put('mf-caret', 4, 3, 1.5, Math.max(el.getBoundingClientRect().height - 6, 10));
      return;
    }
    const f = scale();
    if (!f) return;
    walk(root, (b) => b.items.forEach((it) => {
      if (it.t === 'w' && it.s in SPACES && SPACES[it.s] > 0.5) {
        const r = map.get(it);
        const m = r && shown.marks.find((x) => x.s === r.s && x.e === r.e);
        if (m) {
          const [x, y] = f.at(m.x, m.y + m.h * 0.7);
          put('mf-quad', x, y, m.w * f.k, m.h * 0.15 * f.k);
        }
      }
    }));
    if (pick) {
      const lo = Math.min(pick.a, pick.b);
      const hi = Math.max(pick.a, pick.b);
      const a = spot(pick.block, lo);
      const z = spot(pick.block, hi);
      let top = Math.min(a.y, z.y);
      let bot = Math.max(a.y + a.h, z.y + z.h);
      for (let k = lo; k < hi; k++) {
        const r = map.get(pick.block.items[k]);
        if (r) for (const m of shown.marks) if (m.s >= r.s && m.e <= r.e) {
          top = Math.min(top, m.y);
          bot = Math.max(bot, m.y + m.h);
        }
      }
      const [x0, y0] = f.at(a.x, top);
      const [x1, y1] = f.at(z.x, bot);
      put('mf-pick', Math.min(x0, x1), y0, Math.abs(x1 - x0), y1 - y0);
    }
    if (caret.block !== root) {
      const r = map.get(caret.block);
      const list = r ? shown.marks.filter((m) => (m.s >= r.s && m.e <= r.e && m.e > m.s) || (m.hole && m.s <= r.s && m.e >= r.s)) : [];
      if (list.length) {
        const x0 = Math.min(...list.map((m) => m.x));
        const x1 = Math.max(...list.map((m) => m.x + m.w));
        const y0 = Math.min(...list.map((m) => m.y));
        const y1 = Math.max(...list.map((m) => m.y + m.h));
        const [a, b] = f.at(x0, y0);
        const [c2, d] = f.at(x1, y1);
        put('mf-here', a - 2, b - 1, c2 - a + 4, d - b + 2);
      }
    }
    const c = spot(caret.block, caret.i);
    const [x, y] = f.at(c.x, c.y);
    put('mf-caret', x - 0.75, y, 1.5, Math.max(c.h * f.k, 8));
  }

  function slots() {
    const list = [];
    walk(root, (b) => {
      for (let i = 0; i <= b.items.length; i++) list.push({ block: b, i, p: spot(b, i) });
    });
    return list;
  }

  function nearest(e) {
    const f = scale();
    if (!f) return null;
    const x = (e.clientX - f.r.left) / f.k + shown.box[0];
    const y = (e.clientY - f.r.top) / f.k + shown.box[1];
    let best = null;
    let cost = Infinity;
    for (const s of slots()) {
      const dy = y < s.p.y ? s.p.y - y : y > s.p.y + s.p.h ? y - s.p.y - s.p.h : 0;
      const d = Math.abs(x - s.p.x) + dy * 3 + Math.abs(y - s.p.y - s.p.h / 2) * 0.5 + (s.block.items.length ? 0 : -60);
      if (d < cost) {
        cost = d;
        best = s;
      }
    }
    return best;
  }

  function insert(it) {
    caret.block.items.splice(caret.i, 0, it);
    caret.i++;
  }

  function enter(it, last) {
    const bs = blocksOf(it);
    const b = last ? bs[bs.length - 1] : bs[0];
    caret = { block: b, i: last ? b.items.length : 0 };
  }

  function right() {
    const b = caret.block;
    if (caret.i < b.items.length) {
      const it = b.items[caret.i];
      if (blocksOf(it).length) enter(it, false);
      else caret.i++;
      return true;
    }
    const p = parentOf(root, b);
    if (!p) return false;
    const bs = blocksOf(p.item);
    const k = bs.indexOf(b);
    const next = p.block.items[p.index + 1];
    if (k + 1 < bs.length) caret = { block: bs[k + 1], i: 0 };
    else if (isScript(p.item) && isScript(next)) caret = { block: next.a, i: 0 };
    else caret = { block: p.block, i: p.index + 1 };
    return true;
  }

  function left() {
    const b = caret.block;
    if (caret.i > 0) {
      const it = b.items[caret.i - 1];
      if (blocksOf(it).length) enter(it, true);
      else caret.i--;
      return true;
    }
    const p = parentOf(root, b);
    if (!p) return false;
    const bs = blocksOf(p.item);
    const k = bs.indexOf(b);
    const prev = p.block.items[p.index - 1];
    if (k > 0) caret = { block: bs[k - 1], i: bs[k - 1].items.length };
    else if (isScript(p.item) && isScript(prev)) caret = { block: prev.a, i: prev.a.items.length };
    else caret = { block: p.block, i: p.index };
    return true;
  }

  function step(move) {
    const was = spot(caret.block, caret.i);
    if (!move()) return false;
    for (let n = 0; n < 4; n++) {
      const now = spot(caret.block, caret.i);
      if (Math.abs(now.x - was.x) > 30 || Math.abs(now.y - was.y) > 1 || Math.abs(now.h - was.h) > 1) break;
      const keep = { ...caret };
      if (!move()) {
        caret = keep;
        break;
      }
    }
    return true;
  }

  function vertical(down) {
    const p = parentOf(root, caret.block);
    if (!p || p.item.t !== 'frac') return false;
    const target = down ? p.item.b : p.item.a;
    if (target === caret.block) return false;
    caret = { block: target, i: Math.min(caret.i, target.items.length) };
    return true;
  }

  function nextEmpty(step = 1) {
    const list = order(root);
    const at = list.indexOf(caret.block);
    for (let k = 1; k <= list.length; k++) {
      const b = list[(((at + step * k) % list.length) + list.length) % list.length];
      if (!b.items.length && b !== caret.block) {
        caret = { block: b, i: 0 };
        return true;
      }
    }
    return false;
  }

  function operand() {
    const b = caret.block;
    let j = caret.i;
    while (j > 0 && (b.items[j - 1].t === 'sup' || b.items[j - 1].t === 'sub')) j--;
    if (j === 0) return null;
    const it = b.items[j - 1];
    let start = j - 1;
    if (it.t === 'c' && it.s === ')') {
      let depth = 0;
      for (let m = j - 1; m >= 0; m--) {
        const x = b.items[m];
        if (x.t === 'c' && x.s === ')') depth++;
        if (x.t === 'c' && x.s === '(') depth--;
        if (depth === 0) {
          start = m;
          if (m > 0 && b.items[m - 1].t === 'w') start = m - 1;
          break;
        }
      }
    } else if (it.t === 'c') return null;
    return b.items.splice(start, caret.i - start);
  }

  function fraction() {
    const top = operand();
    const it = { t: 'frac', a: block(top || []), b: block() };
    if (top) caret.i -= top.length;
    insert(it);
    caret = top ? { block: it.b, i: 0 } : { block: it.a, i: 0 };
  }

  function script(t) {
    const it = { t, a: block() };
    insert(it);
    caret = { block: it.a, i: 0 };
  }

  function backspace() {
    const b = caret.block;
    if (caret.i > 0) {
      const it = b.items[caret.i - 1];
      if (join && (it.t === 'w' || it.t === 'n') && it.s.length > 1) {
        it.s = it.s.slice(0, -1);
        it.src = false;
        join = true;
        return;
      }
      if (blocksOf(it).length) {
        if (blocksOf(it).every((x) => !x.items.length)) {
          b.items.splice(caret.i - 1, 1);
          caret.i--;
        } else enter(it, true);
        return;
      }
      b.items.splice(caret.i - 1, 1);
      caret.i--;
      return;
    }
    const p = parentOf(root, b);
    if (!p) return;
    const bs = blocksOf(p.item);
    if (bs.every((x) => !x.items.length)) {
      p.block.items.splice(p.index, 1);
      caret = { block: p.block, i: p.index };
    } else if (p.item.t === 'frac' && b === p.item.b) {
      caret = { block: p.item.a, i: p.item.a.items.length };
    } else {
      const inner = bs.flatMap((x) => x.items);
      p.block.items.splice(p.index, 1, ...inner);
      caret = { block: p.block, i: p.index };
    }
  }

  function type(ch) {
    const b = caret.block;
    const prev = caret.i > 0 ? b.items[caret.i - 1] : null;
    if (/[A-Za-z]/.test(ch)) {
      if (join && prev && prev.t === 'w') {
        prev.s += ch;
        prev.src = false;
      } else insert({ t: 'w', s: ch });
      join = true;
      return;
    }
    if (/\d/.test(ch)) {
      const next = b.items[caret.i];
      if (prev && (prev.t === 'n' || (join && prev.t === 'w' && prev.s.endsWith('.')))) prev.s += ch;
      else if (next && next.t === 'n') {
        insert({ t: 'n', s: ch });
        next.glue = true;
      } else if (join && prev && prev.t === 'w') prev.s += ch;
      else insert({ t: 'n', s: ch });
      join = true;
      return;
    }
    join = false;
    if (ch === '.' && prev && (prev.t === 'w' || prev.t === 'n')) {
      prev.s += '.';
      prev.src = false;
      join = true;
      return;
    }
    if (ch === '/') return fraction();
    if (ch === '^') return script('sup');
    if (ch === '_') return script('sub');
    if (ch === ' ') return;
    if (ch === '(') {
      const call = prev && prev.t === 'w' ? { 'fr.': 'frac', 'rt.': 'sqrt' }[prev.s] : '';
      if (call) {
        b.items.splice(caret.i - 1, 1);
        caret.i--;
        const it = call === 'sqrt' ? { t: 'sqrt', a: block() } : { t: 'frac', a: block(), b: block() };
        insert(it);
        caret = { block: it.a, i: 0 };
        return;
      }
      insert({ t: 'c', s: '(' });
      b.items.splice(caret.i, 0, { t: 'c', s: ')' });
      return;
    }
    if (ch === ')' && b.items[caret.i]?.t === 'c' && b.items[caret.i].s === ')') {
      caret.i++;
      return;
    }
    insert({ t: 'c', s: ch });
  }

  el.addEventListener('keydown', (e) => {
    const k = e.key;
    if (['Shift', 'Control', 'Alt', 'Meta', 'CapsLock'].includes(k)) return;
    if (k.length !== 1 && k !== 'Backspace' && join) {
      join = false;
      draw();
    }
    const mod = e.ctrlKey || e.metaKey;
    let edit = false;
    if (mod && /^[zy]$/i.test(k)) {
      e.preventDefault();
      onExit('after', k.toLowerCase() === 'y' || e.shiftKey ? 'redo' : 'undo');
      return;
    }
    if (mod && k.toLowerCase() === 'a') {
      e.preventDefault();
      pick = { block: root, a: 0, b: root.items.length };
      anchor = { block: root, i: 0 };
      caret = { block: root, i: root.items.length };
      draw();
      return;
    }
    if (mod && e.shiftKey && (k === 'ArrowRight' || k === 'ArrowLeft')) {
      e.preventDefault();
      e.stopPropagation();
      extend(() => {
        const end = k === 'ArrowRight' ? caret.block.items.length : 0;
        if (caret.i === end) k === 'ArrowRight' ? right() : left();
        else caret = { block: caret.block, i: end };
      });
      return;
    }
    if (mod && !e.shiftKey && !e.altKey && /^[cxv]$/i.test(k)) {
      const c = k.toLowerCase();
      if (c !== 'v' && pick) kept = picked();
      if (c === 'x' && pick) {
        const cutNow = () => {
          if (!pick) return;
          cut();
          changed();
        };
        waiting = cutNow;
        setTimeout(() => waiting === cutNow && (waiting = null, cutNow()), 0);
      }
      if (c === 'v') {
        const late = () => kept && pasteText(kept);
        waiting = late;
        setTimeout(() => waiting === late && (waiting = null, late()), 0);
      }
      return;
    }
    if (mod || e.altKey) return;
    if (e.shiftKey && ['ArrowRight', 'ArrowLeft', 'Home', 'End'].includes(k)) {
      e.preventDefault();
      extend(() => {
        if (k === 'ArrowRight') right();
        else if (k === 'ArrowLeft') left();
        else caret = { block: root, i: k === 'Home' ? 0 : root.items.length };
      });
      return;
    }
    if (pick && (k === 'Backspace' || k === 'Delete' || (k.length === 1 && k !== '$'))) {
      cut();
      if (k === 'Backspace' || k === 'Delete') {
        e.preventDefault();
        changed();
        return;
      }
    }
    pick = null;
    anchor = null;
    if (k === 'ArrowRight') {
      join = false;
      if (!step(right)) return onExit('after') || e.preventDefault();
    } else if (k === 'ArrowLeft') {
      join = false;
      if (!step(left)) return onExit('before') || e.preventDefault();
    } else if (k === 'ArrowUp' || k === 'ArrowDown') {
      join = false;
      if (!vertical(k === 'ArrowDown')) return onExit(k === 'ArrowDown' ? 'down' : 'up') || e.preventDefault();
    } else if (k === 'Home' || k === 'End') {
      caret = { block: root, i: k === 'Home' ? 0 : root.items.length };
    } else if (k === 'Escape') {
      return onExit('after') || e.preventDefault();
    } else if (k === 'Enter') {
      if (display && e.shiftKey) {
        caret = { block: root, i: caret.block === root ? caret.i : root.items.length };
        insert({ t: 'c', s: '\n' });
        edit = true;
      } else return onExit('after') || e.preventDefault();
    } else if (k === 'Backspace' && !root.items.length) {
      return onExit('remove') || e.preventDefault();
    } else if (k === 'Backspace') {
      backspace();
      edit = true;
    } else if (k === 'Delete') {
      if (right()) {
        backspace();
        edit = true;
      }
    } else if (k === '$') {
      if (!root.items.length && !display) return onExit('display') || e.preventDefault();
      return onExit('after') || e.preventDefault();
    } else if (k.length === 1) {
      type(k);
      edit = true;
    } else return;
    e.preventDefault();
    if (edit) changed();
    else draw();
  });

  el.addEventListener('mousedown', (e) => {
    e.stopPropagation();
    e.preventDefault();
    el.focus();
    if (join) {
      join = false;
      draw();
    }
    const s = nearest(e);
    if (e.shiftKey && s) {
      extend(() => {
        caret = { block: s.block, i: s.i };
      });
      return;
    }
    if (s) caret = { block: s.block, i: s.i };
    join = false;
    pick = null;
    anchor = { ...caret };
    drag = true;
    window.addEventListener('mousemove', follow);
    window.addEventListener('mouseup', stop);
    paint();
  });

  function follow(e) {
    if (!drag || !(e.buttons & 1)) return stop();
    const s = nearest(e);
    if (!s) return;
    caret = { block: s.block, i: s.i };
    pick = lift(anchor, caret);
    paint();
  }

  function stop() {
    drag = false;
    window.removeEventListener('mousemove', follow);
    window.removeEventListener('mouseup', stop);
  }

  el.addEventListener('dblclick', (e) => {
    const s = nearest(e);
    if (!s || !s.block.items.length) return;
    const items = s.block.items;
    let i = Math.min(s.i, items.length - 1);
    const letter = (x) => x && x.t === 'w' && x.s.length === 1 && /[A-Za-z]/.test(x.s);
    let lo = i;
    let hi = i + 1;
    if (letter(items[i])) {
      while (letter(items[lo - 1])) lo--;
      while (letter(items[hi])) hi++;
    }
    pick = { block: s.block, a: lo, b: hi };
    anchor = { block: s.block, i: lo };
    caret = { block: s.block, i: hi };
    paint();
  });

  el.addEventListener('copy', (e) => {
    e.stopPropagation();
    if (!pick) return;
    e.preventDefault();
    kept = picked();
    e.clipboardData.setData('text/plain', kept);
  });

  el.addEventListener('cut', (e) => {
    e.stopPropagation();
    if (!pick) return;
    e.preventDefault();
    waiting = null;
    kept = picked();
    e.clipboardData.setData('text/plain', kept);
    cut();
    changed();
  });

  function pasteText(raw) {
    const text = raw.replace(/^\s*\$+|\$+\s*$/g, '').trim();
    if (!text) return;
    if (pick) cut();
    const items = parse(text).items;
    caret.block.items.splice(caret.i, 0, ...items);
    caret.i += items.length;
    join = false;
    changed();
  }

  el.addEventListener('paste', (e) => {
    e.stopPropagation();
    e.preventDefault();
    waiting = null;
    pasteText(e.clipboardData.getData('text/plain') || kept);
  });

  el.addEventListener('focus', () => paint());
  el.addEventListener('blur', () => setTimeout(() => {
    if (!el.contains(document.activeElement)) onExit('blur');
  }, 0));

  draw();
  return {
    el,
    act(name) {
      join = false;
      pick = null;
      if (name === 'quad') {
        insert({ t: 'w', s: 'quad' });
        changed();
        return;
      }
      if (!nextEmpty(name === 'prev' ? -1 : 1)) {
        const list = order(root);
        if (name === 'prev') {
          const b = list[Math.max(0, list.indexOf(caret.block) - 1)];
          caret = { block: b, i: 0 };
        } else {
          const b = list[Math.min(list.length - 1, list.indexOf(caret.block) + 1)];
          caret = { block: b, i: b.items.length };
        }
      }
      draw();
    },
    focus(atStart) {
      caret = { block: root, i: atStart ? 0 : root.items.length };
      draw();
      el.focus({ preventScroll: true });
    },
    empty: () => !root.items.length,
  };
}

export function staticMath(src, display, render) {
  const el = document.createElement('span');
  el.className = 'mf-art';
  const put = (out) => {
    el.innerHTML = out?.svg || '';
  };
  const got = render ? render(src.trim(), display) : null;
  if (got && typeof got.then === 'function') got.then(put, () => {});
  else put(got);
  return el;
}
