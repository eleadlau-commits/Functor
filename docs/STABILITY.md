# Stability

Draft. This promise starts with the first release that is not a pre-release (v0.2.0).

## The promise

Each `.fn` file starts with a language version: `functor: 1`. A file with `functor: 1` that compiles with no error in v0.2.0 also compiles in each later release, and it shows the same mathematics.

## What can change in `functor: 1`

| Can change | Cannot change |
|:--|:--|
| New symbols, operations, settings and block kinds | The meaning of a name or an operation |
| New warnings, and better hints | A file with no error starts to give an error |
| Spacing, line breaks, page breaks and glyph shapes, when they get better | Which symbol a recipe gives |
| The look of the default document style | The syntax of math, blocks, references and `set` rules |
| The editor, the app and the command line options | |

A bug fix can change the output of a file that depends on the bug. The release notes then say so.

## A new language version

When a change breaks the promise, it goes into a new version, `functor: 2`. The compiler keeps `functor: 1` working for at least one year after `functor: 2` comes. `functor migrate notes.fn` changes a file from one version to the next, and shows each change.

## Names

Short canonical names are the only form in files, for example `theta.hat`. A canonical name changes only in a new language version. Your own names go in `sym`, in libraries, or in editor aliases.
