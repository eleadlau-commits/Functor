# Functor, new core

This folder holds the remake of Functor. It is written from the start. It does not copy code from `crates/`.

The design is in two documents:

- Philosophy: https://claude.ai/artifact/EpBZ9pVDoiGWfo9NL1WVzV
- Unit spec: https://claude.ai/artifact/VMDC5VPTUptvv1po1MJcQQ

The log of decisions and the development sequence: https://claude.ai/artifact/6WoWC2jCpi9WDrr5NEj8WY

## Crates

| Crate | Job |
|:--|:--|
| `units` (`functor-units`) | Reads math text into the unit tree, and prints the tree back as canonical text. No glyphs. |
| `edit` (`functor-edit`) | The editor. It keeps the source text, the caret and the undo list. It finds the caret places from the unit tree, and applies the editor rules R1 to R7 of the unit spec. Each key changes the text, and the one parser reads it again, so the editor and the compiler cannot disagree. |
| `edit-wasm` (`functor-edit-wasm`) | WebAssembly entry points for `functor-edit`. |

```text
key ──▶ functor-edit ──▶ source text ──▶ functor-units parse ──▶ unit tree
                ▲                                                  │
                └──── caret places + box view (HTML) ◀─────────────┘
```

## Editor test page

`next/edit/page/build.sh` builds the page to `target/edit-page/index.html`. The page has three panes: Boxes, Source and Tree. Each pane is independent. A closed pane is frozen: the engine does not make its view, and the page does not draw it.

## Try it

```text
cargo run -p functor-units -- "x_1^2"
cargo run -p functor-units -- "(a, b; c, d).mat" --json
```

## Tests

`cargo test -p functor-edit` checks the editor rules R1 to R7, and runs 3,000 random key sequences. Each sequence must keep the caret on a caret place, and Undo must return the first text.

`cargo test -p functor-units` checks that every example of the unit spec round-trips, and that 10,000 random inputs round-trip. Set `FUNCTOR_FUZZ` and `FUNCTOR_SEED` for a longer run.
