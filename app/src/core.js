const enc = new TextEncoder();
const dec = new TextDecoder();
let w = null;

export async function load(url) {
  const res = await fetch(url);
  const bytes = await res.arrayBuffer();
  const { instance } = await WebAssembly.instantiate(bytes, {});
  w = instance.exports;
}

function pass(fn, s, ...rest) {
  const b = enc.encode(s);
  const p = w.alloc(b.length);
  new Uint8Array(w.memory.buffer, p, b.length).set(b);
  const r = w[fn](p, b.length, ...rest);
  w.dealloc(p, b.length);
  return r;
}

function out(n) {
  return dec.decode(new Uint8Array(w.memory.buffer, w.out_ptr(), n));
}

function json(n) {
  return JSON.parse(out(n));
}

let defsNow = null;

export const core = {
  ready: () => !!w,
  compile: src => json(pass("compile", src)),
  setDefs(text) {
    if (text === defsNow) return;
    defsNow = text;
    pass("set_defs", text);
  },
  setText: s => pass("set_text", s),
  setDisplay: d => w.set_display(d ? 1 : 0),
  key: k => pass("key", k),
  seek: at => w.seek(at),
  state: () => json(w.state()),
  draw: (src, display) => json(pass("draw", src, display ? 1 : 0)),
  words: () => json(w.words()),
  std: () => out(w.std_text()),
  stdDefault: () => out(w.std_default()),
  long: src => out(pass("long_of", src)),
  checkDef: text => json(pass("check_def", text)),
  setStd(text) {
    defsNow = null;
    return json(pass("set_std", text));
  },
};

export function defLines(text) {
  return text
    .split("\n")
    .filter(l => /^\s*(sym|type) /.test(l))
    .map(l => l.trim())
    .join("\n");
}
