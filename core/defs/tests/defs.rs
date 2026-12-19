use functor_defs::Defs;

fn d() -> Defs {
    let d = Defs::std();
    assert!(d.diags.is_empty(), "{:?}", d.diags);
    d
}

fn long(d: &Defs, s: &str) -> String {
    functor_prim::print(&d.pure_long(s))
}

#[test]
fn canonical_table_5_9() {
    let d = d();
    for (s, c) in [
        ("x_i^2", "(x)_(i)^(2)"),
        ("a/b^2", "((a)/((b)^(2)))"),
        ("x^2/y", "(((x)^(2))/(y))"),
        ("lim_n", "lim_(n)"),
        ("sin(x)^2", "sin(x)^(2)"),
        ("sin(x + 1)", "sin(x + 1)"),
        ("(a + b).hat", "(a + b).hat"),
        ("sin^2.hat", "sin^((2).hat)"),
        ("a/()", "((a)/(()))"),
    ] {
        assert_eq!(d.canonical(s), c, "{s}");
        assert!(d.errors(s).is_empty(), "{s}");
        assert_eq!(d.canonical(c), c, "idempotent {c}");
        assert_eq!(long(&d, c), long(&d, s), "same reading {s}");
    }
}

#[test]
fn pure_table_5_10() {
    let d = d();
    for (s, p) in [
        ("(x)_(i)^(2)", "x_i^2"),
        ("(((a)/(b)))^(2)", "(a/b)^2"),
        ("sin(x)^(2)", "sinx^2"),
        ("(sin.hat)(x)", "sin.hatx"),
        ("(sin.hat)(x + 1)", "(sin.hat)(x + 1)"),
        ("((a)/(()))", "a/()"),
    ] {
        assert_eq!(d.pure(s), p, "{s}");
    }
}

#[test]
fn reading_5_2_and_5_8() {
    let d = d();
    assert_eq!(long(&d, "x_i^2"), "x.attach(sub,i).attach(sup,2)");
    assert_eq!(long(&d, "sin"), "(s i n).alphabet(up)");
    assert_eq!(long(&d, "sin x"), "(s i n).alphabet(up) x");
    assert_eq!(
        long(&d, "sinx"),
        "(s i n).alphabet(up).role(func).attach(next,x)"
    );
    assert_eq!(
        long(&d, "sinxy"),
        "(s i n).alphabet(up).role(func).attach(next,x) y"
    );
    assert_eq!(d.warnings("sinxy").len(), 1);
    assert!(d.errors("sin^(2.hat)(x)").is_empty());
    assert!(d.errors("(sin.hat)(x)").is_empty());
    assert_eq!(
        long(&d, "sin^2(x)"),
        "(s i n).alphabet(up).attach(sup,2).role(func).attach(next,x)"
    );
    assert_eq!(long(&d, "x.turn45"), long(&d, "x.turn(45)"));
    assert_eq!(long(&d, "fx"), long(&d, "f(x)"));
    assert!(d.warnings("fx").is_empty());
    assert_eq!(
        long(&d, "(a + b).p^2"),
        "(a + b).attach(left,lparen,fit).attach(right,rparen,fit).attach(sup,2)"
    );
    assert_eq!(long(&d, "((x))"), "x");
    assert_eq!(long(&d, "(())"), "()");
}

#[test]
fn diagrams_5_15() {
    let d = d();
    let s = "(A, B; C, D).grid.ar(A)(B)(to^f)";
    assert!(d.errors(s).is_empty());
    assert_eq!(
        long(&d, s),
        "(A, B; C, D).grid.connect(A,B,to.role(rel).attach(sup,f))"
    );
}

#[test]
fn errors_6_2() {
    let d = d();
    for s in [
        "a/b/c",
        "a/",
        "sin.hat(x)",
        "sin^2.hat(x)",
        "sin_k(x)",
        "x.qq",
        "x.turn",
    ] {
        assert!(!d.errors(s).is_empty(), "{s} should be an error");
    }
    assert!(d.errors("(a/b)/c").is_empty());
    assert!(d.errors("a/(b/c)").is_empty());
}

#[test]
fn line_errors_5_1() {
    let bad = [
        ("sym (x).q = x", "brackets"),
        ("sym 2x = x", "digit"),
        ("sym ?a = ?a.alphabet(up)", "anchor"),
        ("sym ?a.q = ?b", "variables"),
        ("sym lim = x", "already"),
        ("sym ?a.q = ?a.r\nsym ?a.r = ?a.q", "itself"),
        ("sym foo x", "="),
    ];
    for (line, word) in bad {
        let d = Defs::std_with(line, Box::new(|_| false));
        assert!(
            d.diags.iter().any(|x| x.text.contains(word)),
            "{line}: {:?}",
            d.diags
        );
    }
    let ok = Defs::std_with(
        "sym ?a.q \"a mark\" = ?a.attach(top,dot)",
        Box::new(|_| false),
    );
    assert!(ok.diags.is_empty(), "{:?}", ok.diags);
    assert_eq!(ok.defs.last().unwrap().meaning.as_deref(), Some("a mark"));
}

#[test]
fn objects_section_4() {
    let d = d();
    let src = "(a) (b c) ()";
    let o = d.objects(src);
    assert!(o.contains(&functor_prim::Span::new(0, 3)));
    assert!(o.contains(&functor_prim::Span::new(4, 9)));
}

#[test]
fn canonical_is_idempotent_on_mixes() {
    let d = d();
    let parts = [
        "x",
        "x_i",
        "a/b",
        "sinx",
        "lim_n",
        "(a + b).hat",
        "x^2",
        "sin^2(y)",
        "abs(z)",
        "2.5",
        "\"t\"",
        "(())",
    ];
    let mut seed: u64 = 7;
    for _ in 0..400 {
        let mut s = String::new();
        for k in 0..4 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            if k > 0 {
                s.push(' ');
            }
            s.push_str(parts[(seed >> 33) as usize % parts.len()]);
        }
        if !d.errors(&s).is_empty() {
            continue;
        }
        let c = d.canonical(&s);
        assert_eq!(d.canonical(&c), c, "{s}");
        assert_eq!(long(&d, &c), long(&d, &s), "{s}");
        let p = d.pure(&s);
        assert_eq!(long(&d, &p), long(&d, &s), "pure {s}");
    }
}

#[test]
fn std_phase_5_coverage() {
    let d = d();
    for (s, l) in [
        ("Hom(X, Y)", "(H o m).alphabet(up).role(func).attach(next,(X, Y).attach(left,lparen,fit).attach(right,rparen,fit))"),
        ("GL_n(R.bb)", "(G L).alphabet(up).attach(sub,n).role(func).attach(next,R.alphabet(bb).attach(left,lparen,fit).attach(right,rparen,fit))"),
        ("rt_3(x)", "x.attach(left,radical.attach(presup,3),fit)"),
        ("rt(x)", "x.attach(left,radical,fit)"),
        ("norm(v)", "v.attach(left,dvbar,fit).attach(right,dvbar,fit)"),
        ("sum_(i eq 1)^n", "sum.role(large).attach(sub,(i eq.role(rel) 1)).attach(sup,n)"),
        ("integral_0^1", "integral.role(large,side).attach(sub,0).attach(sup,1)"),
        ("a cup b", "a cup.role(bin) b"),
        ("x.ddot", "x.attach(top,ddot)"),
        ("x.tall2", "x.deform(tall,2)"),
        ("(a, b; c, d).mat", "(a, b; c, d).grid.attach(left,lparen,fit).attach(right,rparen,fit)"),
        ("(1, x; 0, 1).vmat", "(1, x; 0, 1).grid.attach(left,vbar,fit).attach(right,vbar,fit)"),
        ("(n; k).ch", "(n; k).grid.attach(left,lparen,fit).attach(right,rparen,fit)"),
        ("(u, v).ip", "(u, v).attach(left,langle,fit).attach(right,rangle,fit)"),
        ("limsup_n", "(l i m s u p).alphabet(up).role(large).attach(sub,n)"),
        ("Ex(X)", "E.alphabet(up).role(func).attach(next,X.attach(left,lparen,fit).attach(right,rparen,fit))"),
        ("arctan(x)", "(a r c t a n).alphabet(up).role(func).attach(next,x)"),
        ("interr(A)", "(i n t e r r).alphabet(up).role(func).attach(next,A.attach(left,lparen,fit).attach(right,rparen,fit))"),
        ("C^oppo", "C.attach(sup,(o p p o).alphabet(up))"),
        ("x mapsto y", "x mapsto.role(rel) y"),
    ] {
        assert!(d.errors(s).is_empty(), "{s}: {:?}", d.errors(s));
        assert_eq!(long(&d, s), l, "{s}");
    }
}
