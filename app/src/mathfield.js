import { core } from "./core.js";

const SENT = "§§";
const bytes = s => new TextEncoder().encode(s).length;
let active = null;

export function activeField() {
  return active;
}

export class MathField {
  constructor(host, { src = "", display = false, defs = "", onChange, onExit, live = true }) {
    this.host = host;
    this.display = display;
    this.onChange = onChange;
    this.onExit = onExit;
    this.live = live;
    host.classList.add("mf");
    host.innerHTML = `<span class="mf-draw"></span><span class="mf-src" aria-label="Short source"></span><input class="mf-kb" autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck="false" aria-label="Maths input">`;
    this.draw = host.querySelector(".mf-draw");
    this.src = host.querySelector(".mf-src");
    this.kb = host.querySelector(".mf-kb");
    this.last = SENT;
    this.composing = false;
    if (active && active !== this) active.close(false);
    active = this;
    core.setDefs(defs);
    core.setDisplay(display);
    core.setText(src);
    this.bind();
    this.render();
    this.focus();
  }

  focus() {
    this.reset();
    this.kb.focus({ preventScroll: true });
  }

  reset() {
    this.kb.value = SENT;
    this.last = SENT;
    this.kb.setSelectionRange(2, 2);
  }

  render() {
    if (active !== this) return;
    const s = core.state();
    this.state = s;
    this.draw.innerHTML = s.svg;
    this.src.innerHTML = s.html;
    this.paintCaret(s);
    const errs = s.diags.filter(d => d.error).length + (s.draw_errors || []).length;
    this.host.classList.toggle("mf-bad", errs > 0);
    if (this.live && this.onChange) this.onChange(s.text, s);
  }

  edges() {
    const out = [];
    for (const [a, b, x, y, w, hd] of this.state.marks || []) {
      out.push({ k: a, x, y, hd, w, inner: w });
      out.push({ k: b, x: x + w, y, hd, w, inner: w });
    }
    return out;
  }

  paintCaret(s) {
    const svg = this.draw.querySelector("svg");
    if (!svg || !s.marks) return;
    const k = s.caret;
    const ns = "http://www.w3.org/2000/svg";
    const at = this.edges().filter(e => e.k === k).sort((p, q) => p.inner - q.inner)[0]
      || this.edges().filter(e => e.k < k).sort((p, q) => q.k - p.k || p.inner - q.inner)[0]
      || { x: 0, y: -750, hd: 1000 };
    if (s.sel) {
      const [a, b] = s.sel;
      const inside = s.marks.filter(m => a <= m[0] && m[1] <= b && m[4] > 0);
      for (const m of inside) {
        if (inside.some(o => o !== m && o[0] <= m[0] && m[1] <= o[1] && (o[1] - o[0] > m[1] - m[0] || o[4] > m[4]))) continue;
        const r = document.createElementNS(ns, "rect");
        r.setAttribute("class", "mf-sel");
        r.setAttribute("x", m[2] - 20);
        r.setAttribute("y", m[3] - 20);
        r.setAttribute("width", m[4] + 40);
        r.setAttribute("height", m[5] + 40);
        svg.prepend(r);
      }
      svg.style.overflow = "visible";
      return;
    }
    const box = (s.marks || []).filter(([a, b, , , w]) => a < k && k < b && w > 0).sort((p, q) => p[4] - q[4])[0];
    if (box) {
      const r = document.createElementNS(ns, "rect");
      r.setAttribute("class", "mf-box");
      r.setAttribute("x", box[2] - 40);
      r.setAttribute("y", box[3] - 40);
      r.setAttribute("width", box[4] + 80);
      r.setAttribute("height", box[5] + 80);
      r.setAttribute("rx", 60);
      svg.append(r);
    }
    const l = document.createElementNS(ns, "line");
    l.setAttribute("class", "mf-caret");
    l.setAttribute("x1", at.x);
    l.setAttribute("x2", at.x);
    l.setAttribute("y1", at.y - 60);
    l.setAttribute("y2", at.y + Math.max(at.hd, 500) + 60);
    svg.append(l);
    svg.style.overflow = "visible";
  }

  caretEdge() {
    const k = this.state.caret;
    const all = this.edges();
    return all.filter(e => e.k === k).sort((p, q) => p.inner - q.inner)[0] || all.filter(e => e.k < k).sort((p, q) => q.k - p.k)[0];
  }

  vertical(up) {
    const at = this.caretEdge();
    if (!at) return false;
    const mid = at.y + at.hd / 2;
    let best = null;
    let cost = Infinity;
    for (const g of this.edges()) {
      const gm = g.y + g.hd / 2;
      if (up ? gm > mid - 120 : gm < mid + 120) continue;
      if (up ? g.y + g.hd > at.y + 80 : g.y < at.y + at.hd - 80) continue;
      const c = Math.abs(g.x - at.x) + 2 * Math.abs(gm - mid) + g.inner * 0.02;
      if (c < cost) {
        cost = c;
        best = g;
      }
    }
    if (!best) return false;
    core.seek(best.k);
    this.render();
    return true;
  }

  selected() {
    const s = this.state;
    if (!s || !s.sel) return "";
    const b = new TextEncoder().encode(s.text);
    return new TextDecoder().decode(b.slice(s.sel[0], s.sel[1]));
  }

  seekPoint(e) {
    const svg = this.draw.querySelector("svg");
    if (!svg || !this.state.marks) return false;
    const m = svg.getScreenCTM();
    if (!m) return false;
    const pt = new DOMPoint(e.clientX, e.clientY).matrixTransform(m.inverse());
    let best = null;
    let cost = Infinity;
    for (const g of this.edges()) {
      const dy = pt.y < g.y ? g.y - pt.y : pt.y > g.y + g.hd ? pt.y - g.y - g.hd : 0;
      const c = Math.abs(pt.x - g.x) + 3 * dy + g.inner * 0.02;
      if (c < cost) {
        cost = c;
        best = g;
      }
    }
    if (!best) return false;
    core.seek(best.k);
    this.render();
    return true;
  }

  key(k) {
    if (active !== this) return;
    core.key(k);
    this.render();
  }

  close(commit = true, dir = 0) {
    if (active !== this) return;
    const text = this.state ? this.state.text : "";
    active = null;
    this.host.classList.remove("mf");
    if (this.onExit) this.onExit(commit ? text : null, dir);
  }

  bind() {
    const kb = this.kb;
    kb.addEventListener("compositionstart", () => (this.composing = true));
    kb.addEventListener("compositionend", () => {
      this.composing = false;
      setTimeout(() => this.reset(), 0);
    });
    kb.addEventListener("input", () => {
      if (active !== this) return;
      const v = kb.value;
      let i = 0;
      while (i < this.last.length && i < v.length && this.last[i] === v[i]) i++;
      for (let n = this.last.length - i; n > 0; n--) core.key("Backspace");
      let add = v.slice(i);
      if (add.includes("$")) {
        add = add.replace(/\$/g, "");
        if (add) core.key(add);
        this.last = v;
        this.render();
        this.close(true, 1);
        return;
      }
      if (add) core.key(add);
      this.last = v;
      if (!this.composing && v !== SENT) this.reset();
      if (v.length < 1) this.reset();
      this.render();
    });
    kb.addEventListener("keydown", e => {
      if (active !== this) return;
      const s = this.state || { text: "", caret: 0 };
      const atEnd = s.caret >= bytes(s.text);
      const atStart = s.caret === 0;
      if (e.key === "Escape" || (e.key === "Enter" && !e.shiftKey)) {
        e.preventDefault();
        this.close(true, 1);
      } else if (e.key === "ArrowRight" && atEnd && !e.shiftKey) {
        e.preventDefault();
        this.close(true, 1);
      } else if (e.key === "ArrowLeft" && atStart && !e.shiftKey) {
        e.preventDefault();
        this.close(true, -1);
      } else if (e.shiftKey && ["ArrowLeft", "ArrowRight", "Home", "End"].includes(e.key)) {
        e.preventDefault();
        this.key("Shift+" + e.key);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "a") {
        e.preventDefault();
        this.key("SelectAll");
      } else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
        e.preventDefault();
        if (!this.vertical(e.key === "ArrowUp")) this.close(true, e.key === "ArrowUp" ? -1 : 1);
      } else if (e.key === "Backspace" && e.shiftKey) {
        e.preventDefault();
        this.key("Unbox");
      } else if (["ArrowLeft", "ArrowRight", "Home", "End", "Delete"].includes(e.key)) {
        e.preventDefault();
        this.key(e.key);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        this.key("Undo");
      }
    });
    kb.addEventListener("copy", e => {
      const t = this.selected();
      if (!t) return;
      e.preventDefault();
      e.clipboardData.setData("text/plain", t);
    });
    kb.addEventListener("cut", e => {
      const t = this.selected();
      if (!t) return;
      e.preventDefault();
      e.clipboardData.setData("text/plain", t);
      this.key("Backspace");
    });
    kb.addEventListener("paste", e => {
      const t = e.clipboardData.getData("text/plain").replace(/[\r\n$]+/g, " ").trim();
      e.preventDefault();
      if (t) this.key(t);
    });
    kb.addEventListener("blur", () => {
      setTimeout(() => {
        if (active !== this || document.activeElement === kb) return;
        if (this.host.contains(document.activeElement)) this.focus();
        else if (!this.host.matches(":hover")) this.close(true, 0);
      }, 120);
    });
    this.host.addEventListener("pointerdown", e => {
      if (active !== this) return;
      e.preventDefault();
      const t = e.target.closest(".mf-src [data-k]");
      if (e.target.closest(".mf-draw")) {
        if (!this.seekPoint(e)) this.key("End");
      } else if (t) {
        const r = t.getBoundingClientRect();
        const k = +t.dataset.k;
        const end = t.dataset.e ? +t.dataset.e : k;
        core.seek(e.clientX > r.left + r.width / 2 ? end : k);
        this.render();
      } else {
        this.key("End");
      }
      this.focus();
    });
  }
}
