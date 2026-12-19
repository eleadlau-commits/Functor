use functor_core_paper::compile;

const SAMPLE: &str = "---
title: A first paper
author: E
date: 19 Dec 2026
---

sym csum \"a circled sum\" = sum.circle
let n = 3

# Sums {#sec:sums}

The sum $sum_(i eq 1)^n i$ has {n} parts.^[A note with $x^2$.] See @eq:gauss and @thm:main, and [@knuth].

$$ sum_(i eq 1)^n i eq (n (n + 1).p)/2 $$ {#eq:gauss}

::: theorem Gauss {#thm:main}
For all $n$ we have @eq:gauss.
:::

::: proof
Pair the terms.
:::

$$
(a + b).p^2 eq a^2 + 2 a b + b^2
x eq y
$$

- *one* item
- **two** items

| Name | Form |
|:--|:-:|
| hat | $x.hat$ |

[knuth]: D. Knuth, The TeXbook, 1984.
";

#[test]
fn sample_compiles_without_problems() {
    let p = compile(SAMPLE);
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert_eq!(p.title.as_deref(), Some("A first paper"));
    for s in ["(1)", "Theorem 1", "has 3 parts", "<em>one</em>", "<strong>two</strong>", "fn-notes", "The TeXbook", "<table", "fn-num"] {
        assert!(p.html.contains(s), "missing {s}");
    }
    assert_eq!(p.outline.len(), 1);
    let _ = std::fs::write(std::env::temp_dir().join("core-paper-sample.html"), format!("<html><body style='max-width:40em;margin:auto;font-family:serif;font-size:20px'>{}</body></html>", p.html));
}

#[test]
fn problems_are_reported_by_line() {
    let p = compile("# A\n\nSee @nope and $x.qq$.\n\nsym ?a.mk = ?b\n\n::: lemma\nopen\n");
    let has = |line: usize, word: &str| p.diags.iter().any(|d| d.line == line && d.text.contains(word));
    assert!(has(3, "No label"), "{:?}", p.diags);
    assert!(p.diags.iter().any(|d| d.line == 3 && d.error && !d.text.contains("label")), "{:?}", p.diags);
    assert!(has(5, "variables"), "{:?}", p.diags);
    assert!(has(7, "closing"), "{:?}", p.diags);
}

#[test]
fn one_to_one_marks() {
    let p = compile("a_b and x*y* and \\$5");
    assert!(p.html.contains("a_b"));
    assert!(p.html.contains("<em>y</em>"));
    assert!(p.html.contains("$5"));
}
