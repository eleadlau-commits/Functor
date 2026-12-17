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

## Try it

```text
cargo run -p functor-units -- "x_1^2"
cargo run -p functor-units -- "(a, b; c, d).mat" --json
```

## Tests

`cargo test -p functor-units` checks that every example of the unit spec round-trips, and that 10,000 random inputs round-trip. Set `FUNCTOR_FUZZ` and `FUNCTOR_SEED` for a longer run.
