# Functor, new core

This folder holds the remake of Functor. It is written from the start. Only `glyphs` borrows from `crates/`: it uses the glyph engine of `functor-symbols` (font outlines, stretch, bend, taper, cut).

The design is in two documents:

- Philosophy: https://claude.ai/artifact/EpBZ9pVDoiGWfo9NL1WVzV
- Unit spec: https://claude.ai/artifact/VMDC5VPTUptvv1po1MJcQQ

The log of decisions and the development sequence: https://claude.ai/artifact/6WoWC2jCpi9WDrr5NEj8WY

## Crates

| Crate | Job |
|:--|:--|
| `units` (`functor-units`) | Reads math text into the unit tree, and prints the tree back as canonical text. No glyphs. |
| `edit` (`functor-edit`) | The editor. It keeps the source text, the caret and the undo list. It finds the caret places from the unit tree, and applies the editor rules R1 to R7 of the unit spec. Each key changes the text, and the one parser reads it again, so the editor and the compiler cannot disagree. |
| `glyphs` (`functor-glyphs`) | The five glyph primitives: `alphabet`, `deform`, `join`, `clip`, `fill`. It makes one glyph from a unit base and the glyph operations at the start of its chain. Each glyph is kept in a cache by its canonical text. |
| `templates` (`functor-templates`) | Reads `sym` and `type` lines and member lists. It finds each template's primitive operations once, when the line is read, and checks that no template uses itself. Pattern templates such as `?(a)/?(b)` and `d?f/d?x` group units of a row; the caret places stay the same as without the template. A type with `attach(next, ?x)`, such as `fn`, takes the next unit of the row: `tan x`, `tan(x + 1)`, `tan^2 x`. A template may start with a glyph, such as `nil`, to build a new symbol from its inputs: `1.half(2)`. A unit's text does not change: the template only changes how the unit is drawn. |
| `std` | `math.fn`: the standard maths package, written in Functor. It has marks (`hat`, `ddot`, `harpoon` …), alphabets (`bb`, `frak`, `sf` …), deform short forms, the types `fn`, `op`, `large` and `name` with their members, fractions, derivatives, roots, fences, matrices, cases and sign pairs (`!=`, `<=`, `->`). `functor-templates` loads it under the user's lines. A user line with the same name replaces the std line. |
| `edit-wasm` (`functor-edit-wasm`) | WebAssembly entry points for `functor-edit`. |

```text
key ──▶ functor-edit ──▶ source text ──▶ functor-units parse ──▶ unit tree
                ▲                                                  │
                └──── caret places + box view (HTML) ◀─────────────┘
```

## Glyph values

| Primitive | Values |
|:--|:--|
| `alphabet(a)` | up, italic, bold, frak, script, cal, bb, sans, mono |
| `deform(kind, n)` | scale, wide, tall, flip (`x` or `y`), turn (degrees), slant, bend, taper, weight, move (`x`, `y`) |
| `join(u1, …, un)` | any units with glyphs |
| `clip(side, n)` | left, right, top, bottom; `n` is the percent to remove |
| `fill` | no input |

On a symbol (not a letter, digit or Greek letter), `alphabet` first looks for a drawn form of the symbol. If there is none, `bold` makes the outline heavier, `italic` slants it, `up` keeps it, and the other alphabets give an error. A diagonal stretch is `turn`, then `wide`, then `turn` back.

A function input is a bracket glued to the name: `sin(x)`. The brackets of a hole are syntax and are not drawn, so `sin(x)` draws sin x; brackets you want to see go inside, as in `sin((x + 1))`. A name with no template, such as `f`, has no hole, so `f(x)` draws its brackets. `sin x` and `sin (x)` read as sin next to x, and get a warning. A pattern hole takes one unit, or a glued call such as `f(x)`; a hole between two fixed parts, as in `|a + b|`, takes every unit up to the closing part. The editor writes the brackets: `2x/` gives `(2x)/` with the caret in the denominator, and a space after a function name gives `sin()`. A one-unit bracket in a fraction goes away when the caret leaves it, and Backspace in an empty hole removes its brackets. The canonical print removes brackets that a hole does not need: `a/(b)` prints as `a/b`. An empty template hole holds the caret, as in `a/`.

A template written `?(a).name`, such as `?(a).fl`, drops the round brackets of its unit: `(x + 1).fl` shows ⌊x + 1⌋. In a definition line, `=` with a space on each side splits the two sides, so `sym != = ne` works.

A primitive takes a number only when no answer can be computed. Placement is automatic. To nudge a placed unit, move its glyph: `x.attach(top, hat.deform(move, 30, 0))`. `move` shifts the ink and keeps the box.

## Editor test page

`next/edit/page/build.sh` builds the page to `target/edit-page/index.html`. The page has three panes: Boxes, Source and Tree. Each pane is independent. A closed pane is frozen: the engine does not make its view, and the page does not draw it.

## Try it

```text
cargo run -p functor-units -- "x_1^2"
cargo run -p functor-units -- "(a, b; c, d).mat" --json
```

## Tests

`cargo test -p functor-edit` checks the editor rules R1 to R7, and runs 3,000 random key sequences. Each sequence must keep the caret on a caret place, and Undo must return the first text.

`cargo test -p functor-glyphs` checks that every value draws ink, that flip twice and turn back give the first shape, and that bad values give clear errors.

`cargo test -p functor-templates` checks op templates, types, members, filled holes, bad lines and speed. Its `std` tests check that the std package has no errors and that user lines replace std lines.

`cargo test -p functor-edit --test std` writes 24 groups of the old app's constructs in the new syntax. Each must read with no error and no unknown operation.

`cargo test -p functor-units` checks that every example of the unit spec round-trips, and that 10,000 random inputs round-trip. Set `FUNCTOR_FUZZ` and `FUNCTOR_SEED` for a longer run.
