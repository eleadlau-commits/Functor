<p align="center"><img src="docs/logo/wordmark.svg" alt="Functor" width="360"></p>

<p align="center"><b>A typesetting language for mathematics. Symbols are built, not memorised.</b></p>

<p align="center">
<a href="https://github.com/eleadlau-commits/Functor/releases">Download</a> ·
<a href="https://eleadlau-commits.github.io/Functor/play/">Try it in the browser</a> ·
<a href="https://eleadlau-commits.github.io/Functor/reference/">Reference</a> ·
<a href="docs/reference/cheatsheet.fn">Cheat sheet</a> ·
<a href="docs/GUIDE.md">Guide</a>
</p>

# Functor

In LaTeX you learn a command for each symbol. In Functor you learn a few bases and a few operations, and you build the symbol.

```text
$$
sum.circle_(k = 1)^n a_k = integral.x2_D f d x d y,   x in.not A,   theta.hat
$$
```

`sum.circle` is a sum in a circle. `in.not` is "not in". `theta.hat` is an estimate of theta. When the font has the glyph, Functor uses it. When the font does not, Functor builds it, in well under a millisecond.

## Why Functor

- **A grammar, not a dictionary.** A few dozen operations in families such as decorate, enclose, strike, repeat, reflect, style, deform and fence. Each one has one written meaning.
- **Meaning in the source, style in one rule.** Write `object vec: F, v` once. Then `set vec(style: arrow)` or `set vec(style: bold)` changes every vector.
- **Real typesetting.** Knuth-Plass line breaking, TeX hyphenation, a page builder, PDF with embedded fonts.
- **Fast.** The preview changes at each key. Only the blocks that you change are compiled again.
- **Easy for AI models.** No backslashes, short names, and errors with a line, a column and a "Did you mean" hint. The [cheat sheet](docs/reference/cheatsheet.fn) teaches the whole language to a model in one page.

Functor is **not** compatible with LaTeX, on purpose. The [LaTeX map](docs/reference/latex.fn) gives the Functor form for each LaTeX command.

## A document

```text
---
functor: 1
title: Notes on fields
---

object vec: F
sym csum = sum.circle

# Fields {#sec:fields}

A force $F = m a$ acts on the body. See @eq:work.

$$
W = csum_C F cdot d r
$$ {#eq:work}

::: theorem {title="Closed work"}
If $F = nabla phi$, then $W = 0$.
:::
```

More in the [gallery](examples): lecture notes, a short paper with diagrams, and a problem sheet, each with its PDF.

## Get it

| You want | Use |
|:--|:--|
| To try it with no install | The [playground](https://eleadlau-commits.github.io/Functor/play/) |
| An editor with a live preview | The desktop app for Windows, macOS and Linux, from [Releases](https://github.com/eleadlau-commits/Functor/releases) |
| To read `.fn` files on a phone | The Android app (`.apk`) from the same page |
| A command line tool | `functor` from the same page: `functor pdf notes.fn` |
| Math in Claude chats | The [browser extension](extension/README.md) |
| Math on a web page | [`functor.js`](js/README.md) |

Build from source:

```sh
cargo run -p functor-cli -- pdf examples/sample.fn
```

The [guide](docs/GUIDE.md) tells how to build the desktop app, the editor keys, and how the compiler works.

## Status

Functor is young. Releases are pre-releases, and the language can still change. Files that start with `functor: 1` are the files we keep working; see [STABILITY](docs/STABILITY.md).

## Contribute

Issues and pull requests are welcome. Read [CONTRIBUTING](CONTRIBUTING.md) first. Each language change updates the reference in the same pull request.

## Licence

The code is MIT. The glyph outlines come from New Computer Modern through MathJax, under the Apache 2.0 licence. The text fonts are Latin Modern, under the GUST Font License. See [NOTICE](NOTICE).
