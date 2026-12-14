const KEY = 'functor.keys';
const mac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform);
const NAMED = { ' ': 'Space', arrowup: 'Up', arrowdown: 'Down', arrowleft: 'Left', arrowright: 'Right', escape: 'Esc' };

export function comboOf(e) {
  let k = e.key;
  if (!k || ['Control', 'Shift', 'Alt', 'Meta', 'AltGraph', 'CapsLock'].includes(k)) return null;
  const low = k.toLowerCase();
  if (NAMED[low] || NAMED[k]) k = NAMED[low] || NAMED[k];
  else if (/^Key[A-Z]$/.test(e.code ?? '') && (e.altKey || k.length !== 1 || !/[a-z]/i.test(k))) k = e.code.slice(3);
  else if (/^Digit[0-9]$/.test(e.code ?? '') && (e.shiftKey || e.altKey)) k = e.code.slice(5);
  else if (k.length === 1) k = k.toUpperCase();
  else k = k[0].toUpperCase() + k.slice(1);
  const parts = [];
  if (mac ? e.metaKey : e.ctrlKey) parts.push('Ctrl');
  if (mac && e.ctrlKey) parts.push('Control');
  if (e.altKey) parts.push('Alt');
  if (e.shiftKey && (k.length > 1 || /[A-Z0-9]/.test(k))) parts.push('Shift');
  parts.push(k);
  return parts.join('+');
}

export function show(combo) {
  if (!combo) return '';
  if (!mac) return combo;
  return combo.replace('Ctrl+', '⌘').replace('Control+', '⌃').replace('Alt+', '⌥').replace('Shift+', '⇧');
}

function usable(combo) {
  const parts = combo.split('+');
  const key = parts[parts.length - 1];
  return parts.length > 1 ? !(parts.length === 2 && parts[0] === 'Shift') : /^F\d+$/.test(key);
}

export function createShortcuts({ store, commands, insert }) {
  let saved = {};
  try { saved = JSON.parse(store.get(KEY) || '{}') || {}; } catch { saved = {}; }
  const own = saved.own && typeof saved.own === 'object' ? saved.own : {};
  const custom = Array.isArray(saved.custom) ? saved.custom.filter((c) => c && typeof c.text === 'string') : [];
  let map = new Map();
  let recording = false;
  const listeners = new Set();

  const keysOf = (id) => (own[id] ?? commands.find((c) => c.id === id)?.keys ?? []);
  const rebuild = () => {
    map = new Map();
    for (const c of commands) for (const k of keysOf(c.id)) if (!map.has(k)) map.set(k, { cmd: c });
    for (const c of custom) if (c.key && !map.has(c.key)) map.set(c.key, { text: c.text });
    listeners.forEach((f) => f());
  };
  const persist = () => {
    store.set(KEY, JSON.stringify({ own, custom }));
    rebuild();
  };
  const owner = (combo, except) => {
    for (const c of commands) if (c !== except && keysOf(c.id).includes(combo)) return c.label;
    for (const c of custom) if (c !== except && c.key === combo) return `Type ${c.text}`;
    return null;
  };
  const free = (combo, except) => {
    for (const c of commands) {
      if (c === except) continue;
      const ks = keysOf(c.id);
      if (ks.includes(combo)) own[c.id] = ks.filter((k) => k !== combo);
    }
    for (const c of custom) if (c !== except && c.key === combo) c.key = '';
  };

  window.addEventListener('keydown', (e) => {
    if (recording || e.defaultPrevented || e.isComposing) return;
    const combo = comboOf(e);
    if (!combo) return;
    const hit = map.get(combo);
    if (!hit) return;
    if (hit.cmd && hit.cmd.when && !hit.cmd.when()) return;
    e.preventDefault();
    e.stopPropagation();
    if (hit.cmd) hit.cmd.run(e);
    else insert(hit.text);
  }, true);

  let sheet = null;
  const build = () => {
    const scrim = document.createElement('div');
    scrim.className = 'palette-scrim keys-scrim';
    scrim.hidden = true;
    const box = document.createElement('div');
    box.className = 'palette keys-sheet';
    box.setAttribute('role', 'dialog');
    box.setAttribute('aria-modal', 'true');
    box.setAttribute('aria-label', 'Keyboard shortcuts');
    const head = document.createElement('div');
    head.className = 'keys-head';
    head.innerHTML = '<span class="keys-title">Keyboard shortcuts</span><span class="grow"></span>';
    const close = document.createElement('button');
    close.className = 'link';
    close.textContent = 'Done';
    head.append(close);
    const list = document.createElement('div');
    list.className = 'keys-list';
    const foot = document.createElement('div');
    foot.className = 'keys-foot';
    const msg = document.createElement('span');
    msg.className = 'keys-msg';
    msg.setAttribute('role', 'status');
    const resetAll = document.createElement('button');
    resetAll.className = 'link';
    resetAll.textContent = 'Reset all';
    foot.append(msg, resetAll);
    box.append(head, list, foot);
    scrim.append(box);
    document.body.append(scrim);

    const say = (t, warn = false) => {
      msg.textContent = t;
      msg.classList.toggle('warn', warn);
    };

    const record = (btn, done) => {
      recording = true;
      btn.classList.add('recording');
      btn.textContent = 'Press keys…';
      say('Press the new shortcut. Esc stops. Backspace removes it.');
      const stop = () => {
        recording = false;
        window.removeEventListener('keydown', on, true);
        btn.classList.remove('recording');
      };
      const on = (e) => {
        e.preventDefault();
        e.stopPropagation();
        if (e.key === 'Escape') { stop(); say(''); draw(); return; }
        if (e.key === 'Backspace' || e.key === 'Delete') { stop(); done(null); return; }
        const combo = comboOf(e);
        if (!combo) return;
        if (!usable(combo)) { say('Use Ctrl, Alt or a function key, such as Ctrl+Shift+B or F6.', true); return; }
        stop();
        done(combo);
      };
      window.addEventListener('keydown', on, true);
    };

    const row = (label, combo, { onSet, onReset, onRemove, changed }) => {
      const r = document.createElement('div');
      r.className = 'keys-row';
      const name = document.createElement('span');
      name.className = 'keys-name';
      if (label instanceof Node) name.append(label);
      else name.textContent = label;
      const btn = document.createElement('button');
      btn.className = 'keys-key';
      btn.textContent = combo ? show(combo) : 'None';
      btn.title = 'Click, then press the new shortcut';
      btn.addEventListener('click', () => record(btn, onSet));
      r.append(name, btn);
      const act = document.createElement('button');
      act.className = 'link keys-reset';
      if (onRemove) {
        act.textContent = 'Remove';
        act.addEventListener('click', onRemove);
      } else {
        act.textContent = 'Reset';
        act.hidden = !changed;
        act.addEventListener('click', onReset);
      }
      r.append(act);
      return r;
    };

    const draw = () => {
      list.textContent = '';
      let group = '';
      for (const c of commands) {
        if (c.group !== group) {
          group = c.group;
          const g = document.createElement('div');
          g.className = 'keys-group';
          g.textContent = group;
          list.append(g);
        }
        const ks = keysOf(c.id);
        list.append(row(c.label, ks[0], {
          changed: c.id in own,
          onSet: (combo) => {
            if (!combo) { own[c.id] = []; persist(); say(`${c.label} has no shortcut now.`); draw(); return; }
            const was = owner(combo, c);
            free(combo, c);
            own[c.id] = [combo];
            persist();
            say(was ? `${show(combo)} was for ${was}. It is for ${c.label} now.` : `${c.label}: ${show(combo)}`, !!was);
            draw();
          },
          onReset: () => { delete own[c.id]; persist(); say(`${c.label} has its default shortcut again.`); draw(); },
        }));
      }
      const g = document.createElement('div');
      g.className = 'keys-group';
      g.textContent = 'Type text';
      list.append(g);
      for (const c of custom) {
        const input = document.createElement('input');
        input.className = 'keys-text';
        input.value = c.text;
        input.spellcheck = false;
        input.placeholder = 'Text, such as R.bb';
        input.setAttribute('aria-label', 'Text that the shortcut types');
        input.addEventListener('change', () => { c.text = input.value; persist(); });
        list.append(row(input, c.key, {
          onSet: (combo) => {
            const was = combo && owner(combo, c);
            if (combo) free(combo, c);
            c.key = combo || '';
            persist();
            say(was ? `${show(combo)} was for ${was}. It types ${c.text} now.` : '', !!was);
            draw();
          },
          onRemove: () => { custom.splice(custom.indexOf(c), 1); persist(); draw(); },
        }));
      }
      const add = document.createElement('button');
      add.className = 'link keys-add';
      add.textContent = '+ A shortcut that types text';
      add.addEventListener('click', () => {
        custom.push({ key: '', text: '' });
        persist();
        draw();
        const inputs = list.querySelectorAll('.keys-text');
        inputs[inputs.length - 1]?.focus();
      });
      list.append(add);
    };

    const hide = () => { if (!recording) scrim.hidden = true; };
    close.addEventListener('click', hide);
    scrim.addEventListener('mousedown', (e) => { if (e.target === scrim) hide(); });
    box.addEventListener('keydown', (e) => { if (e.key === 'Escape' && !recording) { e.stopPropagation(); hide(); } });
    resetAll.addEventListener('click', () => {
      for (const k of Object.keys(own)) delete own[k];
      persist();
      say('All commands have their default shortcuts again.');
      draw();
    });
    return { scrim, draw, say };
  };

  rebuild();
  return {
    keys: (id) => keysOf(id),
    label: (id) => show(keysOf(id)[0]),
    onChange: (f) => listeners.add(f),
    get isOpen() { return !!sheet && !sheet.scrim.hidden; },
    open() {
      sheet ??= build();
      sheet.say('');
      sheet.draw();
      sheet.scrim.hidden = false;
      sheet.scrim.querySelector('.keys-key')?.focus();
    },
  };
}
