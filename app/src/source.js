import { EditorState, RangeSetBuilder } from "@codemirror/state";
import { EditorView, Decoration, ViewPlugin, keymap, lineNumbers, highlightActiveLine, drawSelection } from "@codemirror/view";
import { history, defaultKeymap, historyKeymap } from "@codemirror/commands";

const marks = {
  math: Decoration.mark({ class: "sx-math" }),
  head: Decoration.mark({ class: "sx-head" }),
  def: Decoration.mark({ class: "sx-def" }),
  blk: Decoration.mark({ class: "sx-blk" }),
  ref: Decoration.mark({ class: "sx-ref" }),
  mark: Decoration.mark({ class: "sx-mark" }),
};

function paint(view) {
  const b = new RangeSetBuilder();
  let display = false;
  for (const { from, to } of view.visibleRanges) {
    for (let pos = from; pos <= to; ) {
      const line = view.state.doc.lineAt(pos);
      const t = line.text;
      if (/^\s*\$\$/.test(t)) {
        const one = /^\s*\$\$.*\$\$/.test(t);
        if (!one) display = !display;
        if (line.to > line.from) b.add(line.from, line.to, marks.math);
      } else if (display) {
        if (line.to > line.from) b.add(line.from, line.to, marks.math);
      } else if (/^\s*(sym|type|let) /.test(t)) {
        b.add(line.from, line.to, marks.def);
      } else if (/^#{1,6} /.test(t)) {
        b.add(line.from, line.to, marks.head);
      } else if (/^\s*:::/.test(t)) {
        b.add(line.from, line.to, marks.blk);
      } else {
        const re = /\$[^$]*\$|@[A-Za-z0-9][\w:.\-]*|\*\*|\*/g;
        let m;
        while ((m = re.exec(t))) {
          const k = m[0][0] === "$" ? marks.math : m[0][0] === "@" ? marks.ref : marks.mark;
          b.add(line.from + m.index, line.from + m.index + m[0].length, k);
        }
      }
      pos = line.to + 1;
    }
  }
  return b.finish();
}

const highlight = ViewPlugin.fromClass(
  class {
    constructor(v) {
      this.decorations = paint(v);
    }
    update(u) {
      if (u.docChanged || u.viewportChanged) this.decorations = paint(u.view);
    }
  },
  { decorations: v => v.decorations }
);

export function newSource(parent, doc, onChange, extra = [], label = "Short source") {
  return new EditorView({
    parent,
    state: EditorState.create({
      doc,
      extensions: [
        lineNumbers(),
        highlightActiveLine(),
        drawSelection(),
        history(),
        keymap.of([...defaultKeymap, ...historyKeymap]),
        EditorView.lineWrapping,
        highlight,
        EditorView.updateListener.of(u => u.docChanged && onChange(u)),
        EditorView.contentAttributes.of({ spellcheck: "false", "aria-label": label }),
        ...extra,
      ],
    }),
  });
}
