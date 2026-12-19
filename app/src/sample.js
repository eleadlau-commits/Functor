export const SAMPLE = `---
title: A first Functor paper
author: E
date: 19 December 2026
---

sym csum "a circled sum" = sum.circle
let n = 3

# Sums {#sec:sums}

The sum $sum_(i eq 1)^n i$ has {n} terms in the first example. Gauss saw that the terms pair up, see @eq:gauss and @thm:gauss.^[The story may not be true, but the proof is.]

$$ sum_(i eq 1)^n i eq (n (n + 1).p)/2 $$ {#eq:gauss}

::: theorem Gauss {#thm:gauss}
For every whole number $n$ the sum of the first $n$ numbers is $(n (n + 1).p)/2$.
:::

::: proof
Write the sum forwards and backwards, and add the two rows term by term.
:::

# Symbols are built {#sec:symbols}

A symbol has a base and a short chain of operations: $x.hat$, $v.vec$, $R.bb^n$, $g.frak$ and $csum$. Fences are calls, such as $abs(x)$ and $norm(v)$.

$$
(a + b).p^2 eq a^2 + 2 a b + b^2
eq b^2 + 2 a b + a^2
$$

| Short source | Drawn |
|:--|:-:|
| \`x_i^2\` | $x_i^2$ |
| \`rt_3(x + 1)\` | $rt_3(x + 1)$ |
| \`(a, b; c, d).mat\` | $(a, b; c, d).mat$ |

# A diagram

$$ (A, B; C, D).cd(A ->^f B, A ->_g C, B ->^h D, C ->_k D) $$

See [@gauss] for more.

[gauss]: C. F. Gauss, Disquisitiones Arithmeticae, 1801.
`;
