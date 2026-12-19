use functor_prim::*;

fn names(w: &str) -> bool {
    matches!(
        w,
        "hat" | "lparen" | "rparen" | "rule" | "sum" | "alpha" | "radical" | "lbracket" | "vbar"
    )
}

fn rd(src: &str) -> Read {
    read(
        src,
        &Options {
            vars: false,
            is_name: &names,
        },
    )
}

fn errors(src: &str) -> Vec<String> {
    rd(src)
        .diags
        .into_iter()
        .filter(|d| d.level == Level::Error)
        .map(|d| d.text)
        .collect()
}

fn round(src: &str) {
    let a = rd(src);
    assert!(a.diags.is_empty(), "{src}: {:?}", a.diags);
    let p = print(&a.row);
    assert_eq!(p, src, "canonical print");
    let b = rd(&p);
    assert_eq!(plain(&a.row), plain(&b.row));
}

#[test]
fn notes_examples_round_trip() {
    for s in [
        "(l i m).attach(sub,n) (a; b).grid.attach(center,rule,fit) + x.attach(top,hat) = () \"for all\" k",
        "1 + 1 + (1 + e.alphabet(bold))",
        "x.attach(sup,(i k))",
        "x.attach(sup,((n)))",
        "(())",
        "(0)",
        "r.alphabet(bb) r.attach(top,n)",
        "(a, b; c, d).grid",
        "lbracket a, b rparen",
        "12.5 + 3",
        "2.hat",
        "x.attach(sub,i).attach(sup,2)",
        "(x).attach(left,lparen,fit).attach(right,rparen,fit)",
    ] {
        round(s);
    }
}

#[test]
fn primitive_errors_of_section_6_1() {
    assert!(errors("lim")[0].contains("glued"));
    assert!(errors("x.")[0].contains("dot"));
    assert!(errors("1.2.3")[0].contains("decimal"));
    assert!(errors("(a b")[0].contains("not closed"));
    assert!(errors("a)")[0].contains("no opening"));
    assert!(errors("sin x")[0].contains("glued"));
    assert!(errors("l i m").is_empty());
}

#[test]
fn a_pair_with_nothing_is_nil_and_nested_pairs_are_kept() {
    let r = rd("() (()) ((x))");
    assert_eq!(r.row.units[0].base, Base::Nil);
    match &r.row.units[1].base {
        Base::Pair(inner) => assert_eq!(inner.units[0].base, Base::Nil),
        b => panic!("{b:?}"),
    }
    match &r.row.units[2].base {
        Base::Pair(inner) => assert!(matches!(inner.units[0].base, Base::Pair(_))),
        b => panic!("{b:?}"),
    }
}

#[test]
fn commas_are_plain_signs_and_operations_split_by_them() {
    let r = rd("(a, b; c, d).grid");
    let g = &r.row.units[0];
    let Base::Pair(row) = &g.base else { panic!() };
    let c = cells(row);
    assert_eq!(c.len(), 2);
    assert_eq!(c[0].len(), 2);
    let x = rd("x.attach(top,hat,fit)");
    assert_eq!(args(x.row.units[0].ops[0].input.as_ref().unwrap()).len(), 3);
}

#[test]
fn glued_units_are_marked() {
    let r = read(
        "(a)(b) c",
        &Options {
            vars: false,
            is_name: &names,
        },
    );
    assert!(!r.row.units[0].glued);
    assert!(r.row.units[1].glued);
    assert!(!r.row.units[2].glued);
}

#[test]
fn variables_only_in_definition_mode() {
    let r = read(
        "?a.attach(sup,?b:fn) ?:T",
        &Options {
            vars: true,
            is_name: &names,
        },
    );
    assert!(r.diags.is_empty());
    assert_eq!(print(&r.row), "?a.attach(sup,?b:fn) ?:T");
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn pick(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn gen_row(r: &mut Rng, depth: u32) -> Row {
    let n = 1 + r.pick(4);
    Row::new((0..n).map(|_| gen_unit(r, depth)).collect())
}

fn gen_unit(r: &mut Rng, depth: u32) -> Unit {
    let k = if depth == 0 { r.pick(6) } else { r.pick(8) };
    let base = match k {
        0 => Base::Letter(['a', 'x', 'k', 'α'][r.pick(4)]),
        1 => Base::Number(["1", "42", "3.5", "0"][r.pick(4)].into()),
        2 => Base::Name(["hat", "sum", "alpha", "top"][r.pick(4)].into()),
        3 => Base::Sign(['+', '-', '=', '<', '/', '^', '_', ',', ';', '|'][r.pick(10)]),
        4 => Base::Text(["for all", "x", ""][r.pick(3)].into()),
        5 => Base::Nil,
        _ => Base::Pair(gen_row(r, depth - 1)),
    };
    let mut u = Unit::new(base, Span::default());
    if !matches!(u.base, Base::Sign(_)) && depth > 0 {
        for _ in 0..r.pick(3) {
            let input = match r.pick(3) {
                0 => None,
                1 => Some(Row::default()),
                _ => Some(gen_row(r, depth - 1)),
            };
            u.ops.push(Op {
                name: ["attach", "grid", "alphabet", "p"][r.pick(4)].into(),
                input,
                span: Span::default(),
            });
        }
    }
    u
}

#[test]
fn random_trees_round_trip() {
    let n: usize = std::env::var("FUNCTOR_FUZZ")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(10_000);
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..n {
        let row = gen_row(&mut r, 3);
        let text = print(&row);
        let back = rd(&text);
        assert!(back.diags.is_empty(), "{text}: {:?}", back.diags);
        assert_eq!(plain(&back.row), plain(&row), "{text}");
        assert_eq!(print(&back.row), text);
    }
}
