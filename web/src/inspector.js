const LAYERS = [
  { name: 'Meaning', sub: 'what it is', empty: (t) => t.form === 'hand', lines: (t) => [t.meaning] },
  { name: 'Style', sub: 'how this type looks', empty: (t) => !t.style.length, lines: (t) => (t.style.length ? t.style : ['No style rule. The recipe sets the look.']) },
  { name: 'Construction', sub: 'recipe', empty: () => false, lines: (t) => [t.recipe], ops: (t) => t.ops },
  { name: 'Glyph', sub: 'outline', empty: () => false, lines: (t) => [t.glyph] },
];

const FORMS = { hand: 'Written by hand', object: 'Object', sym: 'Named symbol', structure: 'Structure' };

export function code(text) {
  const frag = document.createDocumentFragment();
  text.split(/(`[^`]*`)/).forEach((part) => {
    if (part.startsWith('`') && part.endsWith('`') && part.length > 1) {
      const c = document.createElement('code');
      c.textContent = part.slice(1, -1);
      frag.append(c);
    } else if (part) {
      frag.append(part);
    }
  });
  return frag;
}

export function traceAt(traces, line, col) {
  let best = null;
  for (const t of traces) {
    const after = line > t.line || (line === t.line && col >= t.col);
    const before = line < t.endLine || (line === t.endLine && col <= t.endCol);
    if (!after || !before) continue;
    const size = (t.endLine - t.line) * 1000 + t.endCol - t.col;
    if (!best || size < best.size) best = { t, size };
  }
  return best && best.t;
}

export function traceKey(t) {
  return t ? `${t.line}:${t.col}:${t.source}:${t.recipe}:${t.style.join('|')}` : null;
}

export function renderTrace(root, t, svg, fix, onFix) {
  if (!t) {
    const empty = document.createElement('p');
    empty.className = 'dock-empty';
    empty.textContent = 'Put the cursor on a symbol to see its four layers: meaning, style, construction and glyph.';
    root.replaceChildren(empty);
    return;
  }
  const head = document.createElement('div');
  head.className = 'insp-head';
  const pic = document.createElement('div');
  pic.className = 'insp-glyph';
  if (svg) pic.innerHTML = svg;
  const words = document.createElement('div');
  words.className = 'insp-words';
  const src = document.createElement('code');
  src.className = 'insp-source';
  src.textContent = t.source;
  const form = document.createElement('span');
  form.className = `insp-form insp-${t.form}`;
  form.textContent = FORMS[t.form] ?? t.form;
  words.append(src, form);
  head.append(pic, words);
  const rows = document.createElement('ol');
  rows.className = 'insp-layers';
  for (const layer of LAYERS) {
    const li = document.createElement('li');
    li.classList.toggle('empty', layer.empty(t));
    const top = document.createElement('div');
    top.className = 'insp-top';
    const h = document.createElement('span');
    h.className = 'insp-name';
    h.textContent = layer.name;
    const sub = document.createElement('span');
    sub.className = 'insp-sub';
    sub.textContent = layer.sub;
    top.append(h, sub);
    li.append(top);
    for (const text of layer.lines(t)) {
      const p = document.createElement('div');
      p.className = 'insp-main';
      p.append(code(text));
      li.append(p);
    }
    for (const op of layer.ops?.(t) ?? []) {
      const row = document.createElement('div');
      row.className = 'insp-op';
      const c = document.createElement('code');
      c.textContent = `.${op.name}`;
      const m = document.createElement('span');
      m.textContent = op.meaning;
      row.append(c, m);
      li.append(row);
    }
    if (layer.name === 'Meaning' && fix && onFix) {
      const b = document.createElement('button');
      b.className = 'insp-fix';
      b.type = 'button';
      b.title = `Replace ${t.source} with ${fix.text}`;
      b.append('Use ', code(`\`${fix.text}\``));
      b.addEventListener('click', () => onFix(fix));
      li.append(b);
    }
    rows.append(li);
  }
  root.replaceChildren(head, rows);
}

export function createInspector(fn, sink) {
  let shown;
  let seq = 0;
  return async function show(t) {
    const key = traceKey(t);
    if (key === shown) return;
    shown = key;
    const mine = ++seq;
    sink(t || null, '');
    const recipe = t && /^[^\s(]+$/.test(t.recipe) ? t.recipe : null;
    if (!recipe) return;
    const svg = await fn.glyph(recipe);
    if (mine === seq && svg) sink(t, svg);
  };
}
