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
    for s in ["(1)", "Theorem 1", "has 3 parts", "<em>one</em>", "<strong>two</strong>", "fn-side", "The TeXbook", "<table", "fn-num"] {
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

#[test]
fn long_inline_maths_can_break() {
    let p = functor_core_paper::compile("Here $a + b + c + d + e + f + g + h = x_1 + x_2 + x_3 + x_4$ ends.\n\nShort $a + b$ here.\n");
    let first = p.html.split("ends.").next().unwrap();
    assert!(first.matches("<svg").count() >= 8, "{first}");
    assert!(first.contains("<wbr>"));
    let short = p.html.split("Short").nth(1).unwrap();
    assert_eq!(short.matches("<svg").count(), 1);
}

#[test]
fn page_breaks_unnumbered_and_margin_notes() {
    let p = functor_core_paper::compile("---\nnew_page: 1\nunnumbered: remark\n---\n# A\n\nText.^[A note.]\n\n===\n\n# B {-}\n\n# C {#sec:c}\n\n::: remark\nNo number.\n:::\n\n::: theorem {- #thm:t}\nNo number.\n:::\n\n::: lemma\nOne.\n:::\n\nSee @thm:t and @sec:c.\n");
    assert!(p.diags.is_empty(), "{:?}", p.diags.iter().map(|d| &d.text).collect::<Vec<_>>());
    assert_eq!(p.html.matches("fn-pagebreak").count(), 2, "{}", p.html);
    assert!(p.html.contains(">B</h2>"));
    assert!(p.html.contains("<span class=\"fn-num\">2</span> C"));
    assert!(p.html.contains("Remark.</div>"));
    assert!(p.html.contains("Lemma 1.</div>"));
    assert!(p.html.contains("Section 2"));
    assert!(p.html.contains("fn-side"));
    assert!(!p.html.contains("fn-notes"));
    assert_eq!(p.classes, "fn-style-quiet fn-has-notes");
    let c = functor_core_paper::compile("---\nstyle: classic\n---\nText.^[A note.]\n");
    assert!(c.html.contains("fn-notes"));
    assert_eq!(c.classes, "fn-style-classic");
    let bad = functor_core_paper::compile("---\nstyle: fancy\n---\nText.\n");
    assert!(bad.diags.iter().any(|d| d.error && d.line == 2));
}
