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
      const call = x.replace(/\.$/, '');
      if ((call === 'frac' || call === 'sqrt') && peek() === '(') {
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

function single(b) {
  return b.items.length === 1 && ['w', 'n', 'c', 'q'].includes(b.items[0].t) && b.items[0].s !== '\n';
}

export function serialize(b) {
  let out = '';
  let prev = null;
  for (const it of b.items) {
    let s;
    let kind;
    if (it.t === 'frac') {
      s = `frac.(${serialize(it.a)}, ${serialize(it.b)})`;
      kind = 'w';
    } else if (it.t === 'sqrt') {
      s = `sqrt.(${serialize(it.a)})`;
      kind = 'w';
    } else if (it.t === 'sup' || it.t === 'sub') {
      const mark = it.t === 'sup' ? '^' : '_';
      s = mark + (single(it.a) ? serialize(it.a) : `(${serialize(it.a)})`);
      out += s;
      prev = 'script';
      continue;
    } else if (it.t === 'w') {
      s = it.src ? it.s : bad.has(it.s) ? `"${it.s}"` : word(it.s);
      kind = 'w';
    } else {
      s = it.s;
      kind = it.t;
    }
    let gap = out && prev !== 'open' && prev !== 'nl';
    if (kind === 'c' && [')', ',', ';', "'", '!', '\n'].includes(s)) gap = false;
    if (kind === 'c' && s === '(' && (prev === 'w' || prev === 'close' || prev === 'script')) gap = false;
    if (kind === 'n' && prev === 'n') gap = true;
    out += (gap ? ' ' : '') + s;
    prev = s === '(' ? 'open' : s === ')' ? 'close' : s === '\n' ? 'nl' : kind;
  }
  return out;
}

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

export function createField({ src, display, glyph, onChange, onExit, still }) {
  const root = parse(src.trim());
  let caret = still ? { block: null, i: -1 } : { block: root, i: root.items.length };
  let join = false;
  let pick = null;
  const el = document.createElement(display ? 'div' : 'span');
  el.className = display ? 'mf mf-display' : 'mf';
  el.tabIndex = 0;
  el.setAttribute('role', 'math');
  const cache = new Map();

  function changed() {
    draw();
    onChange(serialize(root));
  }

  function glyphOf(s) {
    if (!cache.has(s)) {
      cache.set(s, null);
      const keep = (svg) => {
        cache.set(s, svg || '');
        if (!svg && s.includes('.')) bad.add(s);
        if (el.isConnected) {
          draw();
          if (!svg && s.includes('.')) onChange(serialize(root));
        }
      };
      const got = glyph(s);
      if (got && typeof got.then === 'function') got.then(keep, () => cache.set(s, ''));
      else {
        cache.set(s, got || '');
        if (!got && s.includes('.')) bad.add(s);
      }
    }
    return cache.get(s);
  }

  function drawItem(it, b, i) {
    let n;
    if (it.t === 'w') {
      n = document.createElement('span');
      n.className = 'mf-w';
      const plain = it.s.length === 1;
      const svg = plain || it.s.endsWith('.') || it.s in SPACES ? '' : glyphOf(it.s);
      if (it.s in SPACES) {
        n.className = 'mf-space';
        n.style.width = `${Math.max(SPACES[it.s], 0.25)}em`;
        n.title = it.s;
      } else if (svg) {
        n.classList.add('mf-g');
        n.innerHTML = svg;
      } else if (it.s.includes('.')) {
        n.classList.add('mf-text');
        n.textContent = it.s;
      } else {
        for (const ch of it.s) {
          const c = document.createElement('i');
          c.textContent = ch;
          n.appendChild(c);
        }
      }
    } else if (it.t === 'n' || it.t === 'q') {
      n = document.createElement('span');
      n.className = it.t === 'n' ? 'mf-n' : 'mf-q';
      n.textContent = it.t === 'q' ? it.s.replace(/^"|"$/g, '') : it.s;
    } else if (it.t === 'c') {
      if (it.s === '\n') {
        n = document.createElement('br');
      } else {
        n = document.createElement('span');
        n.className = BIN.has(it.s) ? 'mf-c mf-bin' : REL.has(it.s) ? 'mf-c mf-rel' : it.s === ',' ? 'mf-c mf-punct' : 'mf-c';
        n.textContent = SHOW[it.s] || it.s;
      }
    } else if (it.t === 'frac') {
      n = document.createElement('span');
      n.className = 'mf-frac';
      const top = drawBlock(it.a);
      top.classList.add('mf-num');
      const bot = drawBlock(it.b);
      bot.classList.add('mf-den');
      n.append(top, bot);
    } else if (it.t === 'sqrt') {
      n = document.createElement('span');
      n.className = 'mf-sqrt';
      const sign = document.createElement('span');
      sign.className = 'mf-radical';
      sign.textContent = '√';
      const body = drawBlock(it.a);
      body.classList.add('mf-radicand');
      n.append(sign, body);
    } else {
      n = drawBlock(it.a);
      n.classList.add(it.t === 'sup' ? 'mf-sup' : 'mf-sub');
    }
    n.mfAt = { block: b, i };
    if (pick && pick.block === b && i >= Math.min(pick.a, pick.b) && i < Math.max(pick.a, pick.b)) n.classList.add('mf-picked');
    return n;
  }

  function drawBlock(b) {
    const n = document.createElement('span');
    n.className = 'mf-block' + (b.items.length ? '' : ' mf-empty');
    n.mfBlock = b;
    b.items.forEach((it, i) => {
      if (caret.block === b && caret.i === i) n.appendChild(caretEl());
      n.appendChild(drawItem(it, b, i));
    });
    if (caret.block === b && caret.i === b.items.length) n.appendChild(caretEl());
    return n;
  }

  function caretEl() {
    const c = document.createElement('span');
    c.className = 'mf-caret';
    return c;
  }

  function draw() {
    el.textContent = '';
    const top = drawBlock(root);
    top.classList.add('mf-root');
    el.appendChild(top);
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
    if (k + 1 < bs.length) caret = { block: bs[k + 1], i: 0 };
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
    if (k > 0) caret = { block: bs[k - 1], i: bs[k - 1].items.length };
    else caret = { block: p.block, i: p.index };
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
      if ((it.t === 'w' || it.t === 'n') && it.s.length > 1) {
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
      if (prev && (prev.t === 'n' || (join && prev.t === 'w' && prev.s.endsWith('.')))) prev.s += ch;
      else if (join && prev && prev.t === 'w') prev.s += ch;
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
      const call = prev && prev.t === 'w' ? prev.s.replace(/\.$/, '') : '';
      if (call === 'sqrt' || call === 'frac') {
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
    if (still) return;
    const k = e.key;
    if (['Shift', 'Control', 'Alt', 'Meta', 'CapsLock'].includes(k)) return;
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
      caret = { block: root, i: root.items.length };
      draw();
      return;
    }
    if (mod || e.altKey) return;
    if (e.shiftKey && (k === 'ArrowRight' || k === 'ArrowLeft')) {
      e.preventDefault();
      const b = caret.block;
      if (!pick || pick.block !== b) pick = { block: b, a: caret.i, b: caret.i };
      pick.b = Math.max(0, Math.min(b.items.length, pick.b + (k === 'ArrowRight' ? 1 : -1)));
      caret = { block: b, i: pick.b };
      if (pick.a === pick.b) pick = null;
      draw();
      return;
    }
    if (pick && (k === 'Backspace' || k === 'Delete' || (k.length === 1 && k !== '$'))) {
      const lo = Math.min(pick.a, pick.b);
      pick.block.items.splice(lo, Math.abs(pick.a - pick.b));
      caret = { block: pick.block, i: lo };
      pick = null;
      if (k === 'Backspace' || k === 'Delete') {
        e.preventDefault();
        changed();
        return;
      }
    }
    pick = null;
    if (k === 'ArrowRight') {
      join = false;
      if (!right()) return onExit('after') || e.preventDefault();
    } else if (k === 'ArrowLeft') {
      join = false;
      if (!left()) return onExit('before') || e.preventDefault();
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
    if (still) return;
    e.stopPropagation();
    e.preventDefault();
    el.focus();
    let n = e.target;
    while (n && n !== el && !n.mfAt && !n.mfBlock) n = n.parentNode;
    if (n && n.mfAt) {
      const r = n.getBoundingClientRect();
      const after = e.clientX > r.left + r.width / 2;
      const it = n.mfAt.block.items[n.mfAt.i];
      if (blocksOf(it).length && !after) enter(it, false);
      else caret = { block: n.mfAt.block, i: n.mfAt.i + (after ? 1 : 0) };
    } else if (n && n.mfBlock) {
      caret = { block: n.mfBlock, i: n.mfBlock.items.length };
    }
    join = false;
    pick = null;
    draw();
  });

  el.addEventListener('dblclick', (e) => {
    if (still) return;
    let n = e.target;
    while (n && n !== el && !n.mfAt) n = n.parentNode;
    if (n && n.mfAt) {
      pick = { block: n.mfAt.block, a: n.mfAt.i, b: n.mfAt.i + 1 };
      caret = { block: n.mfAt.block, i: n.mfAt.i + 1 };
      draw();
    }
  });

  el.addEventListener('blur', () => !still && setTimeout(() => {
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

export function staticMath(src, display, glyph) {
  const f = createField({ src, display, glyph, onChange() {}, onExit() {}, still: true });
  f.el.removeAttribute('tabindex');
  f.el.classList.add('mf-still');
  return f.el;
}
