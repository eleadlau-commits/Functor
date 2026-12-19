# Functor core

This folder holds the core built from E's notes of 18 Dec 2026 ("E's notes, 18 Dec", https://claude.ai/artifact/9j6wPW8W6CNg3nnu6F4iUT). It replaces the reading layer of `next/`. Only `next/glyphs` is borrowed.

| Crate | Notes section | Job |
|:--|:--|:--|
| `prim` (`functor-prim`) | 1, 2, 3, 6.1 | Reads and prints the primitive source. |
| `defs` (`functor-defs`) | 4, 5, 6.2 | Reads `sym` and `type` lines, reads the short source with them, expands it to the long source, and prints the canonical and pure forms. |
| `glyph` (`functor-core-glyph`) | 3 (phase 3) | Draws the glyph of a primitive unit with `next/glyphs`. |
| `edit` (`functor-core-edit`) | 6.3, 7 | The editor: the caret lives in the short source, pairs are boxes, typing an anchor adds boxes. |

Dependencies go one way: prim ← defs ← edit, and prim ← glyph.

## Status (18 Dec 2026)

Phases 1 to 4 are built. 29 tests pass: the notes tables of 5.2, 5.8, 5.9, 5.10 and 5.15, the errors of 6.1 and 6.2, the line errors of 5.1, the editor rules of 6.3, and random tests.

Choices that are not in the notes:

- A comma or a semicolon has one space after it in a row: `(a; b)`. In an op input there is no space: `attach(sub,n)`.
- The warning for glued letters comes only when two or more letters have no name, so `sinx` and `fx` give no warning, and `sinxy` does.
- `sup` is a name (`sym sup`) and a value word of `attach`. Inside a primitive op input it stays a value word.
- A name waits until a space or `(` is typed. If a definition gives the unit before the caret a variable (`sin`, `f`, `sin^2`), the editor then writes that box `(())` in place of the space or bracket. Undo gives the name back with no space, as if still typing (E, 19 Dec). This replaces the 6.3 rule that `sin` opens at once.
- Boxes on space (E, 19 Dec): a space finishes the unit before it and writes its canonical form (5.9). A unit left with no space stays as typed. Unbox (Shift+Backspace) turns the unit before the caret back into its pure form. One Undo takes back the change.

Phase 5 (19 Dec): `core/std/math.fn` holds the old std in the new syntax: marks, alphabets, shapes, fences, roots with an index, grids, ~130 names, and the types fn, func, call, name, named, op, large, int, rel and bin. The interior is `interr` and the opposite category is `oppo` (E, 19 Dec), because `int` and `op` are type names.

Not built yet: a page that shows the editor, display of the drawn result, selection by Shift, up and down keys.
