# Functor core

This folder holds the core built from E's notes of 18 Dec 2026 ("E's notes, 18 Dec", https://claude.ai/artifact/9j6wPW8W6CNg3nnu6F4iUT). It replaces `next/`, which is removed. The glyph engine of `next/glyphs` now lives in `core/glyph`.

| Crate | Notes section | Job |
|:--|:--|:--|
| `prim` (`functor-prim`) | 1, 2, 3, 6.1 | Reads and prints the primitive source. |
| `glyph` (`functor-core-glyph`) | 3 | Builds the glyph of a primitive unit: alphabet, deform, join, clip, fill. Borrows `functor-symbols`. |
| `defs` (`functor-defs`) | 4, 5, 6.2 | Reads `sym` and `type` lines, reads the short source with them, expands it to the long source, and prints the canonical and pure forms. |
| `edit` (`functor-core-edit`) | 6.3, 7 | The editor: the caret lives in the short source, pairs are boxes, a space finishes a unit. |
| `layout` (`functor-core-layout`) | 3 | Draws the long source: attach (13 anchors), grid, align, role, space, connect. Borrows the box model, scripts, fences and grids of the old `functor-math`. |
| `paper` (`functor-core-paper`) | text mode | Documents: Markdown with one-to-one marks, `$` and `$$`, labels and `@` refs, `let`, blocks, figures, tables, notes, citations. |
| `wasm` (`functor-core-wasm`) | | WebAssembly entry points for the app and the editor test page. |

Dependencies go one way: prim ← glyph ← layout ← paper, and prim ← defs ← edit. `wasm` uses all of them. The app is in `app/`.

## Status (19 Dec 2026)

Phases 1 to 5, layout, text mode and the app are built. Run `cargo test -p functor-prim -p functor-core-glyph -p functor-defs -p functor-core-edit -p functor-core-layout -p functor-core-paper`, and `npm run build && npm run smoke` in `app/`.

Choices that are not in the notes:

- A comma or a semicolon has one space after it in a row: `(a; b)`. In an op input there is no space: `attach(sub,n)`.
- The warning for glued letters comes only when two or more letters have no name, so `sinx` and `fx` give no warning, and `sinxy` does.
- `sup` is a name (`sym sup`) and a value word of `attach`. Inside a primitive op input it stays a value word.
- A name waits until a space or `(` is typed (E, 19 Dec). Boxes on space is the only editor mode: a space finishes the unit before it and writes its canonical form (5.9). Unbox (Shift+Backspace) gives the pure form. One Undo takes back the change.
- The interior is `interr` and the opposite category is `oppo` (E, 19 Dec), because `int` and `op` are type names.

Layout choices (E left them to me, 19 Dec):

- Two new primitives. `space` is a gap of a fixed kind: `().space(quad)` with thin, med, thick, quad or qquad. `align` sets the column alignment of a grid: `(x, eq y; , eq z).grid.align(right, left)`. The rows of a `$$` block line up at their first relation with no syntax.
- Glyph operations on a bracket pair go to each unit inside: `(s i n).alphabet(up)`.
- A grid puts its middle on the maths axis: the middle row, or the gap between the two middle rows. So `(a; b).grid.attach(center,rule,fit)` is a fraction.
- `attach(left, radical, fit)` also draws the bar over the content.
- `connect` takes one arrow (`.ar`, notes 5.15) or a list of arrows `FROM arrow TO` (`.cd`, E 19 Dec). A cell is named by its content or its place, such as `1.2`. A sup label goes on the left of the arrow's way, a sub label on the right. `=` or `eq` draws a double line.
- In display maths, `role(large)` draws the symbol 1.4 times larger and puts sup and sub above and below; `role(large, side)` keeps them at the side.

The reference for the new language is in `core/reference`. Two pages, `gen/std.fn` and `gen/glyphs.fn`, are made from the code: run `UPDATE=1 cargo test -p functor-core-paper --test reference` after a change to the std or the glyph table. The test also checks that every page compiles without problems, and that the cheat sheet names every primitive, type and dot operation. The old `docs/reference` stays until the desktop app moves to the new core.

Speed: `cargo run --release -p functor-core-paper --example bench -- FILE`. A 3000-line file with 2100 different formulas takes about 90 ms the first time and about 10 ms after an edit, because each drawn formula is kept until the definitions change.

PDF: the app prints its A4 pages; the PDF has the same pages as the page view.

Not built yet: editing the std from the app, and line breaks inside long inline maths.
