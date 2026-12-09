const SEARCH = '<svg viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.5"/><path d="M10.5 10.5 14 14"/></svg>';
const MAX_SYMBOLS = 8;

function score(text, q) {
  const t = text.toLowerCase();
  if (!q) return 1;
  const at = t.indexOf(q);
  if (at === 0) return 100 - t.length / 100;
  if (at > 0) return (/\W/.test(t[at - 1]) ? 80 : 60) - at / 100;
  let i = 0;
  let gaps = 0;
  for (const ch of t) {
    if (ch === q[i]) i++;
    else if (i) gaps++;
    if (i === q.length) return gaps <= q.length * 2 ? 30 - gaps / 10 : 0;
  }
  return 0;
}

export function createPalette({ commands, symbols = [], ops = [], glyph, insert }) {
  const scrim = document.createElement('div');
  scrim.className = 'palette-scrim';
  scrim.hidden = true;
  const box = document.createElement('div');
  box.className = 'palette';
  box.setAttribute('role', 'dialog');
  box.setAttribute('aria-modal', 'true');
  box.setAttribute('aria-label', 'Search or run a command');
  const top = document.createElement('div');
  top.className = 'palette-in';
  top.innerHTML = SEARCH;
  const input = document.createElement('input');
  input.id = 'palette-input';
  input.placeholder = 'Search commands, symbols and operations';
  input.setAttribute('role', 'combobox');
  input.setAttribute('aria-controls', 'palette-list');
  input.setAttribute('aria-expanded', 'true');
  input.spellcheck = false;
  input.autocomplete = 'off';
  top.append(input);
  const list = document.createElement('div');
  list.className = 'palette-list';
  list.id = 'palette-list';
  list.setAttribute('role', 'listbox');
  const foot = document.createElement('div');
  foot.className = 'palette-foot';
  foot.innerHTML = '<span>↑↓ move</span><span>↵ run</span><span>esc close</span>';
  box.append(top, list, foot);
  scrim.append(box);
  document.body.append(scrim);

  let items = [];
  let sel = 0;
  let back = null;

  function matches(q) {
    const found = commands()
      .filter((c) => c.when?.() !== false)
      .map((c) => ({ ...c, s: Math.max(score(c.label, q), score(`${c.group} ${c.label}`, q) * 0.8) }))
      .filter((c) => c.s > 0);
    if (!q) return found;
    found.sort((a, b) => b.s - a.s);
    if (q.length >= 2) {
      const syms = symbols
        .filter((n) => n.kind !== 'space')
        .map((n) => ({ n, s: score(n.name, q) }))
        .filter((x) => x.s >= 60)
        .sort((a, b) => b.s - a.s || a.n.name.length - b.n.name.length)
        .slice(0, MAX_SYMBOLS)
        .map(({ n, s }) => ({ group: 'Insert symbol', label: n.name, note: n.kind, symbol: true, s: s - 20, run: () => insert(n.name) }));
      const bare = q.replace(/^\./, '');
      const opRows = ops
        .map((o) => ({ o, s: score(o.name, bare) }))
        .filter((x) => x.s >= 60)
        .sort((a, b) => b.s - a.s || a.o.name.length - b.o.name.length)
        .slice(0, MAX_SYMBOLS)
        .map(({ o, s }) => ({ group: 'Insert operation', label: `.${o.name}`, note: o.meaning, symbol: true, demo: `x.${o.name}`, s: s - 25, run: () => insert(`.${o.name}`) }));
      found.push(...syms, ...opRows);
      found.sort((a, b) => b.s - a.s);
    }
    return found;
  }

  function draw() {
    const q = input.value.trim().toLowerCase();
    items = matches(q);
    const groups = [];
    for (const it of items) {
      let g = groups.find((x) => x.name === it.group);
      if (!g) groups.push((g = { name: it.group, items: [] }));
      g.items.push(it);
    }
    items = groups.flatMap((g) => g.items);
    sel = Math.min(sel, Math.max(items.length - 1, 0));
    const nodes = [];
    let i = 0;
    for (const g of groups) {
      const h = document.createElement('div');
      h.className = 'palette-group';
      h.textContent = g.name;
      nodes.push(h);
      for (const it of g.items) {
        const row = document.createElement('div');
        row.className = 'palette-item';
        row.id = `palette-item-${i}`;
        row.setAttribute('role', 'option');
        row.setAttribute('aria-selected', String(i === sel));
        if (it.symbol) {
          const c = document.createElement('code');
          c.textContent = it.label;
          const pic = document.createElement('span');
          pic.className = 'palette-glyph';
          row.append(c);
          if (it.note) {
            const n = document.createElement('span');
            n.className = 'note';
            n.textContent = it.note;
            row.append(n);
          }
          row.append(pic);
          if (glyph && it.note !== 'call') Promise.resolve().then(() => glyph(it.demo || it.label)).then((svg) => { if (svg) pic.innerHTML = svg; }).catch(() => {});
        } else {
          const t = document.createElement('span');
          t.textContent = it.label;
          row.append(t);
          if (it.note) {
            const n = document.createElement('span');
            n.className = 'note';
            n.textContent = it.note;
            row.append(n);
          }
          if (it.keys) {
            const k = document.createElement('kbd');
            k.className = 'kbd';
            k.textContent = it.keys;
            row.append(k);
          }
        }
        const at = i;
        row.addEventListener('pointermove', () => move(at - sel));
        row.addEventListener('click', () => run(at));
        nodes.push(row);
        i++;
      }
    }
    if (!items.length) {
      const empty = document.createElement('div');
      empty.className = 'palette-empty';
      empty.textContent = 'Nothing found.';
      nodes.push(empty);
    }
    list.replaceChildren(...nodes);
    input.setAttribute('aria-activedescendant', items.length ? `palette-item-${sel}` : '');
  }

  function move(step) {
    if (!items.length || !step) return;
    sel = (sel + step + items.length) % items.length;
    for (const row of list.querySelectorAll('.palette-item')) row.setAttribute('aria-selected', String(row.id === `palette-item-${sel}`));
    list.querySelector(`#palette-item-${sel}`)?.scrollIntoView({ block: 'nearest' });
    input.setAttribute('aria-activedescendant', `palette-item-${sel}`);
  }

  function run(i) {
    const it = items[i];
    if (!it) return;
    close(false);
    it.run();
  }

  function open(text = '') {
    back = document.activeElement;
    input.value = text;
    sel = 0;
    scrim.hidden = false;
    draw();
    input.focus();
    input.select();
  }

  function close(restore = true) {
    if (scrim.hidden) return;
    scrim.hidden = true;
    if (restore) back?.focus?.();
  }

  input.addEventListener('input', () => {
    sel = 0;
    draw();
  });
  input.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown') move(1);
    else if (e.key === 'ArrowUp') move(-1);
    else if (e.key === 'Enter') run(sel);
    else if (e.key === 'Escape') close();
    else return;
    e.preventDefault();
  });
  scrim.addEventListener('pointerdown', (e) => {
    if (e.target === scrim) close();
  });

  return { open, close, get isOpen() { return !scrim.hidden; } };
}
