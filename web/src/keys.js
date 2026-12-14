import { EditorSelection, Prec } from '@codemirror/state';
import { keymap } from '@codemirror/view';
import { openSearchPanel, gotoLine, findNext, findPrevious } from '@codemirror/search';

function wrapped(doc, from, to, mark) {
  const n = mark.length;
  if (to - from >= 2 * n && doc.sliceString(from, from + n) === mark && doc.sliceString(to - n, to) === mark) return 'inside';
  if (from >= n && doc.sliceString(from - n, from) === mark && doc.sliceString(to, to + n) === mark) return 'outside';
  return null;
}

function bareItalic(doc, from, to, where) {
  const a = where === 'inside' ? from + 1 : from - 1;
  const b = where === 'inside' ? to - 1 : to + 1;
  const before = doc.sliceString(Math.max(0, a - 1), a);
  const after = doc.sliceString(b, b + 1);
  return !(before === '*' && after === '*');
}

export function toggleMark(mark) {
  return (view) => {
    const { state } = view;
    const doc = state.doc;
    const tr = state.changeByRange((r) => {
      const n = mark.length;
      let where = wrapped(doc, r.from, r.to, mark);
      if (where && n === 1 && !bareItalic(doc, r.from, r.to, where)) where = null;
      if (where === 'inside') {
        return {
          changes: [{ from: r.from, to: r.from + n }, { from: r.to - n, to: r.to }],
          range: EditorSelection.range(r.from, r.to - 2 * n),
        };
      }
      if (where === 'outside') {
        return {
          changes: [{ from: r.from - n, to: r.from }, { from: r.to, to: r.to + n }],
          range: EditorSelection.range(r.from - n, r.to - n),
        };
      }
      return {
        changes: [{ from: r.from, insert: mark }, { from: r.to, insert: mark }],
        range: EditorSelection.range(r.from + n, r.to + n),
      };
    });
    view.dispatch(tr, { scrollIntoView: true, userEvent: 'input' });
    return true;
  };
}

export function openReplace(view) {
  openSearchPanel(view);
  requestAnimationFrame(() => {
    const field = view.dom.querySelector('.cm-search input[name=replace]');
    if (field) {
      field.focus();
      field.select();
    }
  });
  return true;
}

export function stamp(now = new Date()) {
  const time = now.toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' });
  return `${time} ${now.toLocaleDateString()}`;
}

export function insertStamp(view) {
  const text = stamp();
  view.dispatch(view.state.replaceSelection(text), { scrollIntoView: true, userEvent: 'input' });
  return true;
}

export const editorKeys = Prec.high(keymap.of([
  { key: 'Mod-b', run: toggleMark('**') },
  { key: 'Mod-i', run: toggleMark('*') },
  { key: 'Mod-f', run: openSearchPanel, scope: 'editor search-panel' },
  { key: 'Mod-h', run: openReplace, scope: 'editor search-panel' },
  { key: 'Mod-g', run: gotoLine },
  { key: 'F3', run: findNext, shift: findPrevious, scope: 'editor search-panel' },
  { key: 'F5', run: insertStamp },
]));
