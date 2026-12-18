# Functor core

This folder holds the core built from E's notes of 18 Dec 2026 ("E's notes, 18 Dec", https://claude.ai/artifact/9j6wPW8W6CNg3nnu6F4iUT). It replaces the reading layer of `next/`. Only `next/glyphs` is borrowed.

| Crate | Notes section | Job |
|:--|:--|:--|
| `prim` (`functor-prim`) | 1, 2, 3, 6.1 | Reads and prints the primitive source. |
| `defs` (`functor-defs`) | 4, 5, 6.2 | Reads `sym` and `type` lines, reads the short source with them, expands it to the long source, and prints the canonical and pure forms. |
| `glyph` (`functor-core-glyph`) | 3 (phase 3) | Draws the glyph of a primitive unit with `next/glyphs`. |
| `edit` (`functor-core-edit`) | 6.3, 7 | The editor: the caret lives in the short source, pairs are boxes, typing an anchor adds boxes. |

Dependencies go one way: prim ← defs ← edit, and prim ← glyph.
