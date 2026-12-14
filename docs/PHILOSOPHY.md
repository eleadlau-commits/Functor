# Symbol philosophy

Functor builds a symbol in four layers. Each layer has one job.

```mermaid
flowchart TB
  M["Meaning<br/><code>object vec: F</code><br/>what the symbol is"] --> S["Style<br/><code>set vec(style: arrow)</code><br/>how this kind looks in this document"]
  S --> C["Construction<br/><code>F.arrow</code>, <code>sum.circle</code><br/>which operations make the glyph"]
  C --> G["Glyph<br/>font outline, or a built outline from the cache"]
```

1. **Meaning.** You say what an object is. `object vec: F` says that `F` is a vector.
2. **Style.** One rule sets how a kind of object looks. `set vec(style: bold)` changes every vector in the document.
3. **Construction.** A recipe is a base and short operations: `theta.hat`, `in.not`, `integral.x2`. Each operation has one meaning.
4. **Glyph.** The compiler uses the font glyph when the font has it. If not, it builds the glyph from the recipe and keeps it in a cache. The cache also goes to disk, so a glyph is built one time only, not one time for each run.

## Rules

These are guidelines. The compiler gives a warning, not an error, when you go against one.

- Use at most three operations on one symbol. If you need more, define a `sym` with a clear name.
- Use the operation whose meaning fits. `hat` is a derived object, `tilde` is a related object, `not` is negation.
- Put meaning in the source and style in one rule. Do not write `F.arrow` in each place. Write `object vec: F` once.
- `deform` is the most general operation. In version 1 it changes existing symbols only. Phase 1 has the first kind: grow along one axis.
- Speed is part of the design. The compiler builds glyphs at compile time and keeps each recipe in a cache.

## Priorities

1. The glyph-building philosophy comes first.
2. No LaTeX compatibility. A tight and systematic symbol grammar. Good documentation and AI conversion help people move from LaTeX.
3. Personal use first. A possible link with Träumerei later.

## Phase 0 scorecard

Each line has a score from 0 to 5. 5 means that phase 0 does all that the principle asks for.

```mermaid
xychart-beta
  title "Phase 0 fit to the philosophy (0 to 5)"
  x-axis ["Meaning", "Style", "Construction", "Glyph", "Guidelines", "Speed", "Tight grammar", "Personal use"]
  y-axis 0 --> 5
  bar [4, 3, 3, 3, 5, 5, 4, 3]
```

| Principle | Score | What phase 0 does | Gap |
|:--|:-:|:--|:--|
| Meaning layer | 4 | `object vec:` declares meaning. Each operation has one written meaning, and the editor shows it. | `vec` is the only kind. Own kinds come in phase 1. |
| Style layer | 3 | `set vec(style: arrow\|bold)` changes all vectors from one rule. | `bold`, `bb`, `frak`, `script` and `up` are still operations in the recipe, so style and construction mix there. |
| Construction layer | 3 | 33 operations in 8 families: decorate, enclose, strike, repeat, reflect, style, magnify, fence. Operations work on a single symbol or on a group. `join.(a, b)` makes one glyph from two symbols. | `deform`, `fuse` and `stretch` are not there yet. The compiler refuses them with a clear message. |
| Glyph layer | 3 | Font glyph first (∮, ∉, ∃, ∀, ħ). Other recipes are built and cached. | Built strokes have one fixed weight. They do not follow the weight of the font, and enclosures are tight on large operators. |
| Guidelines, not rules | 5 | More than three operations gives a warning. Unknown words give a warning with a hint. | None. |
| Speed | 5 | Worst new glyph 0.42 ms (gate 5 ms). Sample document 0.63 ms (gate 100 ms). | None. |
| Tight grammar | 4 | Short names only. No backslashes. Each error has a line, a column and a "Did you mean" hint. | `{n}` values do not work in math yet. |
| Personal use | 3 | The website runs in the browser with no server and keeps your file. Print to PDF works. | No Träumerei link yet. No page breaks for print. |

Total: 30 of 40.

## Structures scorecard

Matrices, vectors, cases and aligned equations use the same four layers as symbols. Before this change they scored 3 of 20. Each layer has a score from 0 to 5.

| Layer | Before | Now | What it does now | Gap |
|:--|:-:|:-:|:--|:--|
| Meaning | 1 | 4 | Kinds: `mat`, `vec`, `cases`, `binom`, `abs`, `norm`, `inner`, `floor`, `ceil`. | Own kinds wait for `kind` in phase 1. |
| Style | 1 | 4 | One rule for each kind: `fence`, `grow`, `body`, `word`. A fence can be any symbol. | Named matrices (`object mat: A`) have no style yet. |
| Construction | 0 | 4 | One `grid`. Fences are an operation family on any group, and `x2` doubles them. `wrap` takes any glyph. | The align point of a chain is always the first relation. |
| Layout | 1 | 4 | Columns, rows and fences that grow. Since phase 1, `stretch` uses `deform`, so thin strokes stay thin. | The align point of a chain is always the first relation. |

Total: 16 of 20 (15 before phase 1 deform).

### Decision: Functor draws its own math

The plan said that phase 0 would use browser MathML. Phase 0 draws math as SVG with its own layout instead. MathML can show only glyphs that are in a font. A built glyph such as `nabla.circle` has no code point, so MathML cannot show it. Own layout makes built glyphs equal to font glyphs. This fits priority 1.

### Key hiccups

- The font data from MathJax has no move command at the start of each path. Browsers did not draw the glyphs. The extractor now adds it.
- The double-struck letters (ℝ, ℕ) are in a separate table in the font package. The extractor now reads it.
- The first "Did you mean" check counted a swap of two letters as two changes. `alpah` got no hint. The check now counts a swap as one change.
- The proxy blocks jsDelivr and GitHub raw files. The font data comes from npm.

## Glyph cache scorecard (D2)

A recipe is built one time. The result and its errors go into the cache. The cache goes to disk, so the next run starts warm.

```mermaid
flowchart LR
  R["Recipe<br/><code>x.hat.box</code>"] --> M{"In memory?"}
  M -- yes --> U["Glyph + its errors"]
  M -- no --> B["Glyph builder"]
  B --> E["Entry: glyph + errors"]
  E --> U
  E -. new entry .-> D[("Disk cache<br/>CLI and desktop: glyphs.txt<br/>website: localStorage")]
  D -. next start, same key .-> M
```

- The cache keeps the errors of a recipe with its glyph. Before, a bad recipe showed its error only the first time. The second use came from the cache with no error, and `glyph_preview` showed the bad glyph.
- The file starts with a key. The key is a hash of the font data and of the glyph builder source. When the builder changes, old files do not load, so a stale glyph cannot show.
- The CLI uses `FUNCTOR_CACHE_DIR`, or the user cache folder. `--no-cache` turns it off. The desktop app uses its app cache folder. The website uses localStorage.

| Principle | Before | Now | What it does now | Gap |
|:--|:-:|:-:|:--|:--|
| Correct errors | 1 | 5 | Each use of a recipe gives its errors, at the right column. | None. |
| Keep across runs | 0 | 5 | CLI, desktop and website load the cache at start and write only new entries. | The cache has no size limit. It grows slowly, about 100 bytes for each recipe. |
| No stale glyphs | – | 5 | A key from the builder source and the font data. | A change to an unrelated part of `math.rs` also clears the cache. This is safe, and costs one cold run. |
| Speed | 5 | 5 | Disk load 0.04 ms for 22 glyphs. Sample document 0.9–1.7 ms after load. | Built glyphs cost less than 1 ms now, so the gain is small today. It grows with `deform`. |

Total: 20 of 20 for the cache. The four layers do not change: Meaning 4, Style 3, Construction 3, Glyph 3. The glyph gap is still stroke weight, not the cache.

## Phase 1 deform

`deform` changes the outline of an existing glyph. Version 1 has one kind: grow along one axis. It moves points and keeps the parts that have detail.

```mermaid
flowchart LR
  A["Glyph outline"] --> B["Cut into 48 bands<br/>along the axis"]
  B --> C["Score each band<br/>flat parts, many strokes, ends"]
  C --> D["Give the extra length<br/>to the plain bands"]
  D --> E["Split curves at band edges<br/>and move the points"]
  E --> F["New outline<br/>in the recipe cache"]
```

- A band with flat parts (serifs, the ends of a bracket, the tip of a brace) keeps its size.
- A band with more strokes than the plainest band (the loop of a script L) keeps its size.
- The 22% at each end of the glyph grows less, so terminals keep their shape.
- Each curve is split where it crosses a band edge. In one band the move is a plain scale, so the curve stays exact.

Where it is used:

- `tall` and `wide` are deform operations. `to.wide` is a long arrow.
- Fences with `grow: stretch` (the default) and the radical use deform. Only one fifth of the growth (as a power) is magnify, so large fences get a little heavier, as in good print.
- The cache key is the glyph and the size rounded up to 2%. Similar heights share one glyph.

| Principle | Score | What phase 1 deform does | Gap |
|:--|:-:|:--|:--|
| Deform is the most general operation | 3 | One kind of deform with two operations and the fence growth. | No bend, slant or taper yet. No deform on a group. |
| Existing symbols only (v1) | 5 | Deform takes any glyph: font, built or styled. | None. |
| Construction layer | 4 | 35 operations in 9 families. | `fuse` is not there yet. |
| Glyph layer | 4 | Stretched fences and letters keep their stroke weight. | The rule of a radical has a fixed weight. |
| Speed | 5 | About 0.2 ms for each new deformed glyph. Sample document: first compile 3.6 ms (was 1.6 ms), warm 0.9 ms. Gate 100 ms. | None. |

### Key hiccups

- Font outlines have no close command. The open end made a straight edge that did not follow the bands, so `⟩` was lopsided. Deform now closes each outline first.
- The loop of a script L has near vertical sides, so the first version stretched the loop. A count of strokes in each band fixed it.

## Symbol coverage (S1 to S3)

The audit found that the font package has 1,519 of 1,521 Unicode math symbols, but Functor named about 100. This change makes the whole font reachable and adds names, recipes and six operations.

```mermaid
flowchart LR
  F["Font package<br/>3,021 glyphs"] --> N["61 new names"]
  F --> R["81 new composites<br/>18 stacks"]
  O["6 new operations<br/>big, rot, ring, harpoon, alt, cal"] --> R
  S["stack.(a, b)"] --> R
  D["Duplicate codes<br/>Ω ohm, Å, µ, ∆, K"] --> W["warning, then one form"]
```

### Operations: what stays out

Twenty operations were proposed. Six stay. Each one closes at least 3 gaps that no other operation can close.

| Operation | Family | Gaps it closes | Why no other operation can do it |
|:--|:--|:-:|:--|
| `big` | magnify | 9 | It changes the class to a large operator with limits |
| `rot` | reflect | 7 | `flip`, `flipv` and `turn` cannot point an arrow up |
| `ring` | decorate | 3 | No ring mark existed |
| `harpoon` | decorate | 3 | A half arrow head, on letters and on arrows |
| `alt` | style | 8 | The other common form of a symbol is a style choice |
| `cal` | style | 26 | TeX calligraphic and script are both used in one text |
| `stack.(a, b)` | call | 18 | The vertical partner of `join` |

Left out: `long` (phase 1 `wide` does it), `ccw` and `cw` (one `rot` is enough), `inside` and `slash` (fewer than 3 gaps), `squig`, `dash`, `sans`, `mono`, `acute`, `grave`, four rare fences and `eval`.

### Duplicates

Some symbols have two Unicode codes, or two names for one look. The rule: one glyph has one name, and a recipe may explain that name (`E.flip` is `exists`). Tests refuse two names or two recipes for one glyph. The only exception is `perp` and `bot`, which share ⊥ but space differently. A typed second code (Ω ohm sign, Å angstrom sign, µ micro sign, ∆ increment, K kelvin sign, ⨯, ⨿, ⟂) gives a warning and shows the one form.

### Scorecard

| Principle | Before | Now | Gap |
|:--|:-:|:-:|:--|
| Meaning layer | 4 | 4 | `mono`, `epi`, `incl` are names, not kinds with a style rule yet |
| Style layer | 3 | 4 | `alt` and `cal` work in one place; there is no document rule such as `set greek(phi: alt)` yet |
| Construction layer | 4 | 5 | `big`, `rot` and `stack` reach the font glyph when it exists and build it when not |
| Glyph layer | 4 | 5 | The whole font package is reachable; typed Unicode gets a math class |
| Guidelines, not rules | 5 | 5 | Duplicate codes give a warning, not an error |
| Speed | 5 | 5 | Worst new glyph 0.89 ms (gate 5 ms). Sample document 0.91 ms warm (gate 100 ms) |
| Tight grammar | 4 | 4 | 41 operations, up from 35; tests stop duplicate names |
| Personal use | 3 | 3 | No change |

Total: 35 of 40 (32 before).

### Key hiccups

- The extractor imported the font files as code. Auto mode refused to run code from a downloaded package, so the extractor now reads the files as text. The 1,385 old glyphs came out byte for byte the same.
- The proxy blocks unicode.org, so the math class table comes from Unicode names (Python 15.1 data), not from the official MathClass file.
- The glyph table grew from 0.69 MB to 1.42 MB. The website download grows by about the same before compression.
- `…` (U+2026) stays out of the table, because Functor builds its dots from periods.
## Diagrams and 2D structures

A 2D structure is **positions + relations**. The grid gives the positions. The kind adds the relation.

```mermaid
flowchart LR
  G["grid<br/>positions"] --> F["+ fence<br/>mat, vec, cases, binom"]
  G --> A["+ align point<br/>chain in display math"]
  G --> E["+ arrows<br/>diagram"]
```

- `diagram.(A, B; C, D | f: A to B, g: A to C)`: the cells, a bar, then each arrow as a map. An arrow names its cells by content, or by position (`2.1`) when two cells have the same content.
- The arrow is any relation glyph. It grows with `wide` (deform) when it has a long straight part (`to`, `=`, `implies`, `mapsto`), and it turns to the angle of the edge. A glyph with no straight part (`sim`) keeps its size, with a line on each side.
- A script on a relation is a label: `A to^f B`. The arrow grows to fit the label. This also covers `=^"def"`.
- Inline is a style rule, not syntax: `set mat(inline: small|full)`, the same for `vec` and `diagram`. Default `small`.
- `plain_share` in `deform.rs` decides if a glyph can grow. It counts the bands that have only straight lines along the axis.

| Layer | Score | What it does now | Gap |
|:--|:-:|:--|:--|
| Meaning | 4 | An arrow is a map `f: A to B`. Cells are named by content, not by direction letters. Arrow kinds come from the symbol names (`epi`, `cong`, ...). | No own arrow kinds with `kind` yet. |
| Style | 3 | `set diagram(gap:, inline:)`, `set mat(inline:)`, `set vec(inline:)`. Labels go to the outer side by default. | No rule for the arrow head or the label side for all arrows. |
| Construction | 4 | No new drawing code: a font arrow, `wide` deform, and a turn. | No curved arrows (needs a bend deform), no 2-cells. |
| Layout | 3 | Gaps grow to fit labels. Edges stop at the cell box. | Crossing arrows and parallel arrows are not handled. |

Total for diagrams: 14 of 20 (0 before). Matrices stay at 16 of 20.

### Key hiccups

- The first test for "can this glyph grow" also needed the fewest crossings, so `implies` (two bars) failed. The test now looks only at straight bands.
- A bar `|` inside a table cell ends the cell, so the reference tables do not show `diagram` code. The examples are in code blocks.

## Arrow kinds, Greek rule, Yoneda glyph

The symbol audit left three gaps. This change closes them.

```mermaid
flowchart LR
  M["Meaning<br/><code>f: A mono B</code>"] --> S["Style<br/><code>set mono(style: hook)</code>"]
  S --> N["Glyph name<br/><code>incl</code> ↪"]
  G["<code>phi</code> in the source"] --> R["<code>set greek(phi: alt)</code>"] --> P["ϕ"]
  Y["<code>yo</code>"] --> B["Built outline<br/>U+3088 よ"]
```

- `mono`, `epi` and `incl` are arrow kinds. A rule picks one of four glyph names: `tail` (`mono` ↣), `twohead` (`epi` ↠), `hook` (`incl` ↪), `plain` (`to` →). Each glyph keeps one name, so the duplicate rule and its tests do not change. The rule works in diagrams.
- `set greek(phi: alt, pi: up)` puts a style operation in front of each use of the letter. A style operation in the source wins. `alt` works only on the six letters with a second form; the others give an error with the list.
- `yo` is the only symbol that needs a new glyph. The font has no よ, so the glyph builder draws it from two brush strokes. The width of a stroke follows its direction (vertical parts thick, horizontal parts thin) and the tail gets thinner. The result is a filled outline, so it has a stroke weight near the font, not the fixed weight of built strokes. A typed よ gives the same glyph.

| Principle | Before | Now | Gap |
|:--|:-:|:-:|:--|
| Meaning layer | 4 | 5 | Built-in kinds only. Own kinds still wait for `kind`. |
| Style layer | 4 | 5 | Rules exist for Greek letters and arrows. There is no rule for other symbol forms yet, such as `set le(style: slant)`. |
| Construction layer | 5 | 5 | No new operations. |
| Glyph layer | 5 | 5 | `yo` is drawn in code. It is close to the font weight, but it is not from a type designer. |
| Guidelines, not rules | 5 | 5 | Bad values give an error with a "Did you mean" hint. |
| Speed | 5 | 5 | The `yo` outline is about 120 points. Symbol bench worst 1.16 ms (gate 5 ms). Reference page 0.41 ms warm (gate 100 ms). |
| Tight grammar | 4 | 4 | One new name (`yo`) and two new `set` targets. No new syntax. |
| Personal use | 3 | 3 | No change. |

Total: 37 of 40 (35 before). Diagrams: Style goes from 3 to 4, because one rule now sets the arrow head of each kind. Diagrams total 15 of 20.

### Key hiccups

- The first よ had a small loop and a thick stem, so the counter almost closed. A larger loop and thinner strokes fixed it.
- `set greek` takes 25 option names. The generated set rules page shows one row for it, not 25.

## Deform kinds and diagrams v2

Deform now has one general tool: move each point of the outline with a map. Each new kind is only a map.

```mermaid
flowchart LR
  O["Glyph outline"] --> S["Split lines and curves<br/>into short pieces"]
  S --> M["Move each point with the map<br/>bend, taper"]
  M --> T["Turn each control point<br/>with the local slope"]
  T --> C["New outline<br/>in the recipe cache"]
  O --> A["slant: one shear<br/>no new outline"]
```

| Operation | Map | Use |
|:--|:--|:--|
| `bend` | the long axis goes on an arc of 60 degrees; the cross axis goes along the radius, so strokes keep their width | `to.wide.bend`, curved arrows |
| `slant` | a shear of 12 degrees | `A.slant` |
| `taper` | the cross axis scales from one third at the start to full size at the end | `to.wide.taper` |
| (internal) `cut` | removes the ink in a band and closes the outline along the cut | the gap at a crossing |

Diagrams v2 uses the same tools. Each arrow is one glyph: the arrow is grown with `wide`, then `cut` at each crossing, then bent with `bend`, then turned to the angle.

- Curved arrow: `f: A to.bend B`. `to.bend.flipv` curves to the right. The same `bend` as on one symbol, so there is no new syntax.
- 2-cell: `alpha: f implies g`. An arrow between two arrow names is a 2-cell. It goes from the middle of one arc to the middle of the other.
- Crossing: automatic. The arrow written first gets a gap. `set diagram(cross: plain)` turns it off.

| Principle | Score | What it does now | Gap |
|:--|:-:|:--|:--|
| Deform is the most general operation | 5 (was 3) | Five deform operations from two tools (bands, point map). Curved arrows and crossings are deforms. | None for v1. |
| Existing symbols only (v1) | 5 | All five take any glyph. | None. |
| Speed | 5 | A bent or cut arrow is about 0.1 ms. Symbol bench worst 2.1 ms, gate 5 ms. | Diagram edge glyphs are not in the disk cache. |

| Diagram layer | Score | What it does now | Gap |
|:--|:-:|:--|:--|
| Meaning | 5 (was 4) | A 2-cell is a map between maps: `alpha: f implies g`. | None. |
| Style | 4 | `set diagram(cross: gap or plain)`, and the arrow kind rules from the change above. | The bend angle is fixed at 30 degrees at each end. |
| Construction | 5 (was 4) | Curved arrows and 2-cells use `bend` and font glyphs, no own drawing code. | None. |
| Layout | 4 (was 3) | Crossings get a gap. Gaps grow for curved arrows. | Loops, and a curved arrow can touch an arrow next to it. |

Total for diagrams: 18 of 20 (was 15).

### Key hiccups

- The first 2-cell between two curved arrows had no room for the double arrow. A curved arrow now makes the gap between its cells larger.
- The first test for 2-cells found no error for `f implies B`, because B is a cell. The check now looks at each end alone.

## Diagram loops and bend angles

A loop is an arrow from a cell to the same cell. A bend angle is style.

```mermaid
flowchart LR
  A["<code>e: A to A</code>"] --> B["Score each side<br/>arrows that leave, cells next to it,<br/>loops already there"]
  B --> C["Free side<br/>ties go to the outer side, then up"]
  C --> D["<code>rot</code> +90°, <code>turn</code> +180°"]
  D --> E["Same arrow glyph:<br/><code>wide</code>, then <code>bend</code> to 150°"]
```

- `e: A to A` is a loop. It uses the same arrow glyph as other arrows. The glyph is grown with `wide` and bent with the same arc as `bend`, but to 150° at each end. There is no own drawing code for a loop.
- The loop goes to a free side. `rot` and `turn` move it. They keep their symbol meaning: a quarter turn to the left, and a half turn.
- `set diagram(bend: small | normal | large | degrees)` sets one bend step for the file. Each `bend` on an arrow adds one step, up to 80°. The meaning (this arrow curves) stays in the source, and the angle is one rule.
- The gap between two cells grows with the bend angle, and with a loop that faces the next cell.

| Diagram layer | Score | What it does now | Gap |
|:--|:-:|:--|:--|
| Meaning | 5 | A loop is a map from an object to itself: `A to A`. No new word. | None. |
| Style | 5 (was 4) | `set diagram(bend:)` sets the angle for the file. | None for the file. One arrow with its own angle needs `bend.bend` or a rule. |
| Construction | 5 | Loops use `wide` and the `bend` arc. `rot` and `turn` keep their meaning. | None. |
| Layout | 4 | Loops go to a free side, and gaps grow for loops and steep bends. | A loop that you move onto an arrow (with `rot` or `turn`) crosses it. A curved arrow can still touch an arrow next to it. |

Total for diagrams: 19 of 20 (was 18).

### Key hiccups

- A rule with `set` is read for the whole file. A test page with two angles showed the same angle twice. The before and after pictures use two files.
- At 60° the arrow head of a curved arrow touched the cell. The end of a curved arrow now stops a little earlier when the angle is steep.
- A loop that faced the next cell sat on the arrow between the two cells. The gap now grows to hold the loop and the arrow.

## Incremental preview

"Speed is part of the design" also applies to the live preview. Before this change, each key compiled the whole file, made all of its HTML again (4 MB for an 850-line note) and replaced the whole preview. The compile also ran on the main thread of the browser.

```mermaid
flowchart LR
  K["Key"] --> P["Parse the whole file<br/>labels, numbers, rules"]
  P --> H["Hash each top-level block<br/>lines relative to the block"]
  H -->|"same hash"| C["Reuse the HTML from the cache"]
  H -->|"new hash"| R["Render this block only"]
  C --> D["Send only new HTML"]
  R --> D
  D --> M["Patch only the changed<br/>nodes in the preview"]
```

- The parse still reads the whole file. It is cheap (2 ms for 3,400 lines), and it gives the correct numbers, labels and rules for each block.
- The hash of a block has its content with lines relative to the block, the document rules, the width, and the targets of its `@` references. A block that only moves down is not rendered again. A block whose equation number or reference text changes is rendered again.
- The margin-note number and the paragraph indent flow from block to block. A cached block keeps how many notes it adds, not an absolute number.
- The compiler runs in a Web Worker on the website. The desktop app keeps one session in the native compiler.
- `functor bench file.fn` now prints the time of one edit. Gate: 16 ms, one frame.

| Measure | Before | After |
|:--|:-:|:-:|
| 850-line note, native compile for one key | 28 ms | 1.7 ms |
| 850-line note, key to painted preview (browser, with 30 to 60 ms wait) | 249 ms | 62 ms |
| 3,400-line note, key to painted preview | 898 ms | 120 ms |
| Longest main-thread block, 3,400 lines | 1,131 ms | 60 ms |
| HTML sent for one key, 850 lines | 4.7 MB | about 50 KB |

| Principle | Score | What it does now | Gap |
|:--|:-:|:--|:--|
| Speed | 5 | Only changed blocks render. Only changed nodes change in the preview. The main thread stays free. | A change to a rule, the width or a heading number above renders many blocks again, as it must. |
| Correctness | 5 | A test compares the incremental HTML, problems and traces with a full compile after many edits. The browser test compares the preview with a full compile. | None. |
| One code path | 4 | The full compile uses the same block renderer as the session. | The PDF still sets the whole file each time. |

### Key hiccups

- The browser test found a margin-note bug: a cached block kept an absolute note number, so notes after a deleted note had the wrong number. The cache now keeps the count that each block adds.
- A space at the end of a line does not change a block, so the preview does not change. This is correct, but it made the first timing script wait for ever.

## Page breaks

A page break at a heading is style. A page break in one place is layout in the source.

```mermaid
flowchart LR
  A["<code>set heading(new_page: 1)</code>"] --> B["Parser marks each heading<br/>of level 1 that has text before it"]
  C["<code>===</code> on its own line"] --> D["Page break block"]
  B --> E["PDF: forced break<br/>compact skips the right column"]
  D --> E
  B --> F["HTML: dashed line on screen,<br/>new page when printed"]
  D --> F
```

- One rule for all headings of a level and above. Chapters, sections and subsections use the same option with a different number. There is no new chapter level.
- `===` is one new line form. It looks like a heavy `---` rule. It has no keyword and no backslash.
- A heading right after the title does not start a page, so `new_page: 1` does not leave the title alone on a page. Two breaks in a row give one break.

| Principle | Score | What it does | Gap |
|:--|:-:|:--|:--|
| Meaning | 4 | A heading stays a heading. The rule says only how it starts on the page. | `===` is layout in the source, not meaning. It is for the few places that a rule cannot cover. |
| Style | 5 | One `set heading(new_page:)` rule for the whole file, the same as `numbering`. | None. |
| Tight grammar | 4 | One option and one line form. Clear errors for a bad level, `===` in a block, and `===` under a line of text (a Markdown heading). | `===` is new syntax. |
| Personal use | 5 (was 3) | Chapters on new pages in the PDF and in print. The phase 0 gap "No page breaks for print" is closed. | No odd-page start for two-sided print. |

Total for page breaks: 18 of 20.

### Key hiccups

- Kerning splits a word into more than one text draw in the PDF, so the first test could not find "Alpha". The tests use words with no kerning pair.
- In `compact`, a forced break goes to the next column. A heading break now also skips the empty right column.

## Dock panels for problems and symbols

The Problems list and the symbol inspector are now two dock panels. Each panel can sit under the editor, at the side of the window, or in its own window. The desktop app opens a Tauri window. The website opens a browser window.

```mermaid
flowchart LR
  C["Compile output<br/>problems + traces"] --> M["Main window<br/>dock manager"]
  M -->|docked| B["Bottom or side dock"]
  M -->|"state message"| W["Panel window<br/>panel.html"]
  W -->|"jump, dock"| M
  M -.->|"desktop: Tauri events<br/>web: BroadcastChannel"| W
```

- One render function per panel. The dock and the panel window use the same code, so a popped panel shows the same thing as a docked panel.
- The panel window has no compiler. The main window sends the problems, the trace and the glyph SVG. The window opens fast and the compile stays in one place.
- The place of each panel stays in local storage. A panel that was in its own window comes back to its dock after a reload.

| Principle | Score | What it does | Gap |
|:--|:-:|:--|:--|
| Meaning | 5 | The Symbol panel shows the four layers. More room at the side or in a window makes the layers easy to read next to the preview. | None. |
| Personal use | 4 | Put the problems on a second screen, or keep the symbol layers open beside the page. | No drag and drop between docks. A popped panel does not come back as a window after a restart. |
| One code path | 5 | Web and desktop use the same panel page and the same messages. Only the transport is different. | None. |
| Speed | 5 | No new compile work. A panel window gets data only when it changes. | None. |

Total for dock panels: 19 of 20.

### Key hiccups

- Tauri sends an event to all windows, the sender too. Each message has a `from` field, and each side ignores its own messages.
- A web pop-out can be blocked by the browser. The editor then says so in the status line, and the panel stays in its dock.


## Signs outside the text font

A sign such as `③`, `→` or `Ω` in text had no glyph in the text font. The PDF left a gap, and the page view drew a fallback font squeezed into half an em. Now the text parser sends each such sign to the math engine. A circled number becomes the recipe `(3).circle`, so it uses the same built glyph as math.

```mermaid
flowchart LR
  T["Sign in text"] --> F{"Text font has it?"}
  F -->|yes| X["Text glyph"]
  F -->|no| C{"Circled number or letter?"}
  C -->|yes| R["Recipe (3).circle"]
  C -->|no| M{"Math font has it?"}
  M -->|yes| G["Math glyph"]
  M -->|no| W["Warning"]
```

| Principle | Score | What it does | Gap |
|:--|:-:|:--|:--|
| Construction | 5 | One form for each sign: text `③` and math `(3).circle` are the same recipe and the same cached glyph. In math, `③` gives an error with the hint `(3).circle`. | None. |
| Glyph | 4 | The font glyph when there is one, otherwise a built glyph. The ink box of a circle is now the circle, so a circled glyph has no extra space at its right. | A sign that neither font has (for example CJK) still leaves a gap, with a warning. |
| Personal use | 5 | Notes with circled diagram marks look the same in HTML, the page view and the PDF. | None. |
| Speed | 5 | One font lookup for each sign outside Latin text. | None. |

Total: 19 of 20.

### Key hiccups

- The arc bounds in `path_points` added the radius to the end point, not the center. The ink box of each circle was too wide by one radius.
- A fraction had only 0.04 em of space at each side, so `frac.(y z, L^2) 2 Omega` put the 2 against the superscript. Each side now has 0.1 em more, near the space TeX uses.

## Context rules and the standard package, step 0

Rule: the context can change the spacing and the size of a construct, but never its meaning. The page [Context rules](reference/math/context.fn) lists every place where the context changes how a construct is set. A test puts `_` and `^` on each named symbol and checks that the result is a script, unless a listed rule says otherwise.

```mermaid
flowchart LR
  S["x_S on a symbol"] --> Q{"Arrow or eq?"}
  Q -- yes --> L["label above or below<br/>A to^f B"]
  Q -- no --> I["index at the side<br/>x approx_S y"]
  R["set NAME(scripts: label or side)"] -.-> Q
```

| Change | Before | Now |
|:--|:--|:--|
| Script on a relation | Always a label: `approx_S` put S under the glyph, and `equiv_n` stretched the glyph | A label only on arrows and `=`; an index on other relations. In a diagram, a label on any relation |
| Function name and bracket | A thin space: "Hom (S)" | The bracket touches: Hom(S). `Hom S` keeps the thin space |
| `(mod n)` | No space before it | A quad in display math, 8 mu in text |

| Layer (standard notation) | Before | Now | Gap |
|:--|:-:|:-:|:--|
| Meaning | 2 | 3 | Own function names exist since #54. No modules yet. |
| Style | 1 | 2 | `set NAME(scripts:)` for relations. No style for function names. |
| Construction | 3 | 3 | No change. |
| Layout | 2 | 4 | Bracket, index and mod spacing follow print use. |

Total: 12 of 20 (8 before). The modules (`use logic`, ...) are the next step.

### Key hiccups

- A parse node does not keep the name of its glyph, so the parser decides label or index from the source text of the base, and it follows `sym` names.
- The edge of a diagram read only labels. It now also reads an index on a relation, so `f: A sim_g B` still has a label.

## Standard modules, step 2

`use logic` loads a standard module. A module is a file of `sym` lines in `functor-symbols/std/`, so it adds no new syntax and you can read it as Functor.

```mermaid
flowchart LR
  U["use logic"] --> F["std/logic.fn<br/>sym Th = &quot;Th&quot; ..."]
  F --> S["your sym table"]
  S --> G["upright function names"]
  W["Th with no use"] -. warning .-> H["hint: write use logic"]
```

- Six modules: `algebra` (24 names), `logic` (12), `cat` (17), `analysis` (12), `prob` (10), `linalg` (6).
- A test refuses a module name that hides a built-in name, and a name with two looks in two modules (`Mod` is in `logic` and `cat` with one look).
- A name from a module that is not loaded gives a warning that names the module.

| Layer (standard notation) | Before | Now | Gap |
|:--|:-:|:-:|:--|
| Meaning | 3 | 4 | Modules hold function names only. No own kinds yet. |
| Style | 2 | 2 | No style rule for function names or named categories yet. |
| Construction | 3 | 4 | A module is plain `sym` lines, read by the same code as your own. |
| Layout | 4 | 4 | No change. |

Total: 14 of 20 (12 after step 0). Next: `kind` (named categories with one style rule), then `use "file.fn"`.

### Key hiccups

- The branch rules allow one branch, so steps 0 and 2 are in one PR.
- `use` works in documents only. A single formula in functor-js cannot load a module yet, because the declarations live in `functor-paper`.
