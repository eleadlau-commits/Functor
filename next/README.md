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
| `templates` (`functor-templates`) | Reads `sym` and `type` lines and member lists. It finds each template's primitive operations once, when the line is read, and checks that no template uses itself. Pattern templates such as `?(a)/?(b)` group units of a row; the caret places stay the same as without the template. A type with `attach(next, ?x)`, such as `fn`, takes a bracket glued to the name: `tan(x)`, `tan(x + 1)`, `tan^2(x)`. A template may start with a glyph, such as `nil`, to build a new symbol from its inputs: `1.half(2)`. A unit's text does not change: the template only changes how the unit is drawn. |
| `std` | `math.fn`: the standard maths package, written in Functor. It has marks (`hat`, `ddot`, `harpoon` …), alphabets (`bb`, `frak`, `sf` …), deform short forms, the types `fn`, `op`, `large`, `int` and `name` with their members, fractions, roots, fences, matrices, cases and sign pairs (`!=`, `<=`, `->`). `functor-templates` loads it under the user's lines. A user line with the same name replaces the std line. |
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

A template applies only when the source has its whole shape, brackets included. This is the full-shape rule: a box on screen is always `()` in the source, and `()` in the source is always a box.

- A function input is a bracket glued to the name: `sin(x)`. The whole inside is one input, so `sin(x, y)` is sin of the run x, y. The brackets of a hole are syntax and are not drawn, so `sin(x)` draws sin x; brackets you want to see go inside, as in `sin((x + 1))`. A name with no template, such as `f`, has no hole, so `f(x)` draws its brackets.
- `sin` alone, `sin x` and `sin (x)` are the name sin only. They get an info note, not a warning.
- A pattern hole takes one unit, or a glued call such as `f(x)`. A hole between two fixed parts, as in `|a + b|`, takes every unit up to the closing part. Every hole must be filled: `a/` is a plain slash, and `a/()` is a fraction with an empty box.
- An operation template needs exactly its inputs: `x.ac` and `x.hat()` are errors. A type input that is not given is left out: a member `p` of `marked` draws plain, `p.marked(dot)` draws the mark.
- Holes `?a` exist only in definition lines. In the source, `?` is a plain sign. A hole name used twice in a definition, as in `sym ?a + ?a = …`, still means the same unit twice.

The editor writes the brackets: `2x/` gives `(2x)/()` with the caret in the denominator, `/` with nothing before it gives `()/()`, and a space or a digit after a function name gives `sin()` or `sin(2)`. A letter after a function name stays a letter, so `tangle` and `sine` type as words. Typing just before an empty `()` goes into it. A one-unit bracket in a fraction goes away when the caret leaves it, and Backspace in an empty hole removes its brackets. Arrows move and Backspace and Delete only delete: they never move the caret into a unit. Next to a unit with parts (`x^2`, `x.ac(dot)`, `sin(x)`'s input), the first press selects it and the second deletes it. Next to a pair that only groups, as in `(b)` or `[a, b]`, they remove the pair and keep the inside. The canonical print removes brackets that a hole does not need: `a/(b)` prints as `a/b`. It also puts one space between two units of a product (`sin(x)y` prints as `sin(x) y`), except in a call such as `f(x)` and after a number, as in `2x`.

Round brackets before an operation are syntax and are not drawn: `(a + b).hat` puts the hat over a + b, and `(x + 1).paren` draws its own brackets once. To show the brackets, double them: `((a + b)).hat`. The canonical print removes a pair that holds one unit (`(x).hat` prints as `x.hat`), and the editor does the same when the caret leaves. There is no `group` primitive: a bracket is the only way to group. In a pattern, a hole written `?(a)` drops the round brackets of its unit, as in the fraction. Fences that hold content are calls, like `rt(x)`: `abs(x)`, `norm(v)`, `fl(x)`, `ce(x)`. A hole right after a name takes only a glued bracket, so `abs x` is the name and x. `|` is a plain sign, as in `a | b`. In a definition line, `=` with a space on each side splits the two sides, so `sym != = ne` works.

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

## Big operators and roots

- `role(large)` puts the scripts of a unit under and over it: `lim_(x -> 0)`, `sum_(i=1)^n`. `role(large, side)` keeps them at the side. The std type `int` uses it for `integral` and `oint`. The second value of `role` comes from the fixed family `under`, `side`.
- Inline text (phase 6) will put the limits at the side. For now the box view draws them as in display.
- `rt_n(x)` puts the index on the radical sign: `?a.attach(left, radical.attach(presup, ?n), fit)`. The box view stretches the radical to the height of its content and draws the bar over it.

## Diagrams

- `(A, B; C, D).cd(A ->^f B, A ->_g C, B ->^h D, C ->_k D)` draws a commutative diagram. Each input is one arrow: a cell, an arrow sign, a cell.
- A cell is named by what it holds. When two cells hold the same thing, write its place, as in `1.2` (row 1, column 2). A name in more than one cell is an error.
- The arrow sign is `->`, `=` or a name with the role `rel` (`to`, `mapsto`, `implies` …). Its sup is the label on the left of the arrow, and its sub the label on the right. Diagonal arrows join any two cells.
- `.cd` is the std line `sym ?a.cd(?b) = ?a.grid.connect(?b)`. An operation template with one input takes the whole bracket, commas included, as a call does (`sin(x, y)`). The primitive `connect` reads the arrows.
