import { PANELS, setBadge } from './panels.js';
import { openLink, native, iconButton, ICONS } from './link.js';

const KEY = 'functor.dock';
const PLACES = ['bottom', 'side'];
const BLOCKED = 'The browser blocked the new window. Allow pop-ups for this page, then try again.';

function readSaved(store) {
  try {
    return JSON.parse(store.get(KEY)) || {};
  } catch {
    return {};
  }
}

export async function createDock({ store, docks, toggles, onJump, onNote }) {
  const id = native ? 'desktop' : Math.random().toString(36).slice(2, 10);
  const names = Object.keys(PANELS).sort((a, b) => (PANELS[a].order ?? 0) - (PANELS[b].order ?? 0));
  const saved = readSaved(store);
  const state = {};
  const data = {};
  const els = {};
  const wins = {};
  const picked = { bottom: saved.picked?.bottom ?? null, side: saved.picked?.side ?? null };
  const strips = {};

  for (const name of names) {
    const s = saved[name] || {};
    const home = PLACES.includes(s.home) ? s.home : 'side';
    state[name] = { home, place: s.place === 'hidden' ? 'hidden' : home };
    data[name] = PANELS[name].empty;
    els[name] = build(name);
    toggles[name].addEventListener('click', () => toggle(name));
  }

  for (const place of PLACES) {
    const strip = document.createElement('div');
    strip.className = 'dock-tabs';
    strip.setAttribute('role', 'tablist');
    strip.setAttribute('aria-label', place === 'side' ? 'Inspector' : 'Bottom panels');
    docks[place].prepend(strip);
    strips[place] = strip;
  }

  const send = await openLink(id, onMessage);
  layout();
  names.forEach(paint);

  window.addEventListener('pagehide', () => {
    if (!native) send({ from: 'main', type: 'close' });
  });

  function build(name) {
    const p = PANELS[name];
    const el = document.createElement('section');
    el.className = 'dock-panel';
    el.id = `panel-${name}`;
    el.dataset.panel = name;
    el.setAttribute('aria-label', p.label);
    const head = document.createElement('header');
    head.className = 'dock-head';
    const title = document.createElement('span');
    title.className = 'dock-title';
    title.textContent = p.title;
    const badge = document.createElement('span');
    badge.className = 'dock-badge';
    badge.hidden = true;
    const tools = document.createElement('span');
    tools.className = 'dock-tools';
    const move = iconButton('side', 'Move to the side', 'move');
    const pop = iconButton('pop', 'Open in its own window', 'pop');
    const hide = iconButton('close', 'Hide the panel', 'hide');
    move.addEventListener('click', () => moveTo(name));
    pop.addEventListener('click', () => popOut(name));
    hide.addEventListener('click', () => setPlace(name, 'hidden'));
    tools.append(move, pop, hide);
    head.append(title, badge, tools);
    head.addEventListener('dblclick', (e) => {
      if (!e.target.closest('button')) popOut(name);
    });
    const body = document.createElement('div');
    body.className = 'dock-body';
    if (name === 'symbol') body.setAttribute('aria-live', 'polite');
    el.append(head, body);
    el.tools = tools;
    return el;
  }

  function docked(name) {
    return PLACES.includes(state[name].place);
  }

  function inDock(place) {
    return names.filter((n) => state[n].place === place);
  }

  function current(place) {
    const here = inDock(place);
    if (!here.includes(picked[place])) picked[place] = here[0] ?? null;
    return picked[place];
  }

  function drawStrip(place) {
    const strip = strips[place];
    const here = inDock(place);
    const on = current(place);
    const tabs = here.map((name) => {
      const b = document.createElement('button');
      b.className = 'dock-tab';
      b.id = `dock-tab-${name}`;
      b.dataset.panel = name;
      b.setAttribute('role', 'tab');
      b.setAttribute('aria-selected', String(name === on));
      b.setAttribute('aria-controls', `panel-${name}`);
      const label = document.createElement('span');
      label.textContent = PANELS[name].title;
      const count = document.createElement('span');
      count.className = 'dock-count';
      const info = PANELS[name].count?.(data[name]);
      count.textContent = info?.text ?? '';
      count.className = `dock-count ${info?.tone ?? ''}`;
      count.hidden = !info?.text;
      b.append(label, count);
      b.addEventListener('click', () => select(name));
      b.addEventListener('dblclick', () => popOut(name));
      return b;
    });
    const tools = on ? els[on].tools : null;
    strip.replaceChildren(...tabs, ...(tools ? [tools] : []));
  }

  function layout() {
    for (const name of names) {
      const { place } = state[name];
      const el = els[name];
      const head = el.querySelector('.dock-head');
      if (el.tools.parentNode !== head) head.append(el.tools);
      if (PLACES.includes(place)) {
        docks[place].append(el);
        const other = place === 'bottom' ? 'side' : 'bottom';
        const move = el.tools.querySelector('[data-act="move"]');
        move.innerHTML = ICONS[other];
        move.title = other === 'side' ? 'Move to the side' : 'Move to the bottom';
        move.setAttribute('aria-label', move.title);
      } else el.hidden = true;
    }
    for (const place of PLACES) {
      const on = current(place);
      for (const name of inDock(place)) els[name].hidden = name !== on;
      drawStrip(place);
      const any = !!on;
      docks[place].hidden = !any;
      document.body.classList.toggle(`has-${place}-dock`, any);
    }
    for (const name of names) {
      const { place } = state[name];
      const t = toggles[name];
      const shown = PLACES.includes(place) ? picked[place] === name : place === 'window';
      t.setAttribute('aria-pressed', String(shown));
      t.title = place === 'window' ? `${PANELS[name].title} is in its own window. Click to show it` : shown ? `Hide the ${PANELS[name].title} panel` : `Show the ${PANELS[name].title} panel`;
    }
    store.set(KEY, JSON.stringify({ ...state, picked }));
  }

  function select(name) {
    const { place } = state[name];
    if (!PLACES.includes(place)) return;
    picked[place] = name;
    layout();
    paint(name);
  }

  function paint(name) {
    const p = PANELS[name];
    if (docked(name)) {
      const el = els[name];
      p.render(el.querySelector('.dock-body'), data[name], onJump);
      setBadge(el.querySelector('.dock-badge'), p.badge(data[name]));
      const count = strips[state[name].place].querySelector(`[data-panel="${name}"] .dock-count`);
      const info = p.count?.(data[name]);
      if (count) {
        count.textContent = info?.text ?? '';
        count.className = `dock-count ${info?.tone ?? ''}`;
        count.hidden = !info?.text;
      }
    } else if (state[name].place === 'window') {
      send({ from: 'main', type: 'state', panel: name, data: data[name] });
    }
  }

  function setPlace(name, place) {
    state[name].place = place;
    if (PLACES.includes(place)) {
      state[name].home = place;
      picked[place] = name;
    }
    layout();
    paint(name);
  }

  function moveTo(name) {
    setPlace(name, state[name].place === 'side' ? 'bottom' : 'side');
  }

  function toggle(name) {
    const { place, home } = state[name];
    if (place === 'window') focusWin(name);
    else if (place === 'hidden') setPlace(name, home);
    else if (picked[place] !== name) select(name);
    else setPlace(name, 'hidden');
  }

  function back(name) {
    if (state[name].place !== 'window') return;
    wins[name] = null;
    setPlace(name, state[name].home);
  }

  function panelUrl(name) {
    return `panel.html?p=${name}&id=${id}`;
  }

  async function popOut(name) {
    if (document.body.classList.contains('mobile')) return;
    if (state[name].place === 'window') return focusWin(name);
    const ok = native ? await popNative(name) : popWeb(name);
    if (!ok) return;
    state[name].place = 'window';
    layout();
  }

  function popWeb(name) {
    const w = window.open(panelUrl(name), `functor-${id}-${name}`, 'popup,width=560,height=440');
    if (!w) {
      onNote(BLOCKED);
      return false;
    }
    wins[name] = w;
    const timer = setInterval(() => {
      if (!w.closed) return;
      clearInterval(timer);
      if (wins[name] === w) back(name);
    }, 500);
    return true;
  }

  async function popNative(name) {
    const { WebviewWindow } = await import('@tauri-apps/api/webviewWindow');
    const label = `panel-${name}`;
    const have = await WebviewWindow.getByLabel(label).catch(() => null);
    if (have) await have.close().catch(() => {});
    const w = new WebviewWindow(label, {
      url: panelUrl(name),
      title: `${PANELS[name].title} · Functor`,
      width: 560,
      height: 440,
      minWidth: 300,
      minHeight: 180,
    });
    return new Promise((resolve) => {
      w.once('tauri://created', () => {
        wins[name] = w;
        resolve(true);
      });
      w.once('tauri://error', (e) => {
        onNote(`The window did not open: ${e.payload ?? 'unknown error'}`);
        resolve(false);
      });
      w.once('tauri://destroyed', () => {
        if (wins[name] === w) back(name);
      });
    });
  }

  function focusWin(name) {
    const w = wins[name];
    if (!w) return back(name);
    if (native) w.setFocus().catch(() => {});
    else w.focus();
  }

  function closeWin(name) {
    const w = wins[name];
    wins[name] = null;
    if (w) Promise.resolve(w.close()).catch(() => {});
  }

  async function focusMain() {
    if (!native) return window.focus();
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    getCurrentWindow().setFocus().catch(() => {});
  }

  function onMessage(msg) {
    const name = msg.from;
    if (!PANELS[name]) return;
    if (msg.type === 'hello') {
      send({ from: 'main', type: 'state', panel: name, data: data[name] });
    } else if (msg.type === 'jump') {
      onJump(msg.line, msg.col, msg.fix);
      focusMain();
    } else if (msg.type === 'dock') {
      const w = wins[name];
      back(name);
      wins[name] = w;
      closeWin(name);
    }
  }

  return {
    update(name, value) {
      data[name] = value;
      paint(name);
    },
    state: () => JSON.parse(JSON.stringify(state)),
    show(name) {
      const { place, home } = state[name];
      if (place === 'window') focusWin(name);
      else if (place === 'hidden') setPlace(name, home);
      else select(name);
    },
    hide(name) {
      if (PLACES.includes(state[name].place)) setPlace(name, 'hidden');
    },
  };
}
