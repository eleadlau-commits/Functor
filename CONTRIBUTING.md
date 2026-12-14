# Contribute to Functor

Thank you for your help. Functor is young, so the language can still change. Read this page before you start.

## Before you write code

- For a bug, open an issue with the smallest `.fn` file that shows it.
- For a new symbol, operation or language construct, open an issue first. Tell what the mathematics means, not only how it looks. Functor puts meaning in the source and style in one rule (see [PHILOSOPHY](docs/PHILOSOPHY.md)).
- Functor does not try to be compatible with LaTeX. A request to accept LaTeX syntax will be closed. A request for a better Functor form of a LaTeX command is welcome.

## Build and test

```sh
cargo test --workspace
cargo run -p functor-cli -- pdf examples/sample.fn
```

The editor and the desktop app: see the [guide](docs/GUIDE.md).

## Rules for a pull request

1. The crates depend one way only: `functor-symbols` ← `functor-math` ← `functor-paper`. Do not import a higher crate from a lower one.
2. Each change to the language updates the reference in the same pull request:
   - Run `cargo run -p functor-cli -- ref gen`.
   - Update the hand pages in `docs/reference` and the cheat sheet `docs/reference/cheatsheet.fn`.
   - Add a row to `docs/reference/latex.fn` when a LaTeX command gets a new Functor form.
3. `cargo test --workspace` passes. The reference tests fail when a page is old or does not compile.
4. No code comments. Names and small functions tell what the code does.
5. Write docs in short, simple sentences (ASD-STE100 Simplified Technical English when you can).
6. Fill in the pull request template, with a short "Philosophy fit" note.

## Licence

By sending a pull request, you agree that your work is under the MIT licence of this project.
