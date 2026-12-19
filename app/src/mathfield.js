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
    host.innerHTML = `<div class="mf-draw"></div><div class="mf-src" aria-label="Short source"></div><input class="mf-kb" autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck="false" aria-label="Maths input">`;
    this.draw = host.querySelector(".mf-draw");
    this.src = host.querySelector(".mf-src");
    this.kb = host.querySelector(".mf-kb");
    this.last = SENT;
    this.composing = false;
    if (active && active !== this) active.close(false);
    active = this;
    core.setDefs(defs);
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
    const errs = s.diags.filter(d => d.error).length + (s.draw_errors || []).length;
    this.host.classList.toggle("mf-bad", errs > 0);
    if (this.live && this.onChange) this.onChange(s.text, s);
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
    kb.addEventListener("blur", () => {
      setTimeout(() => {
        if (active === this && document.activeElement !== kb && !this.host.matches(":hover")) this.close(true, 0);
      }, 120);
    });
    this.host.addEventListener("pointerdown", e => {
      if (active !== this) return;
      e.preventDefault();
      const t = e.target.closest(".mf-src [data-k]");
      if (t) {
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
