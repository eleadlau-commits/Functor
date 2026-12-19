import { foldService, foldGutter, codeFolding, foldAll } from "@codemirror/language";

const sections = foldService.of((state, from) => {
  const line = state.doc.lineAt(from);
  if (!/^# /.test(line.text)) return null;
  let end = line;
  for (let n = line.number + 1; n <= state.doc.lines; n++) {
    const l = state.doc.line(n);
    if (/^# /.test(l.text)) break;
    end = l;
  }
  return end.number > line.number ? { from: line.to, to: end.to } : null;
});

export const sectionFolding = [sections, codeFolding({ placeholderText: "…" }), foldGutter({
    markerDOM: open => {
      const el = document.createElement("span");
      el.className = "chev" + (open ? " open" : "");
      el.title = open ? "Fold this section" : "Open this section";
      return el;
    },
  })];
export { foldAll };
