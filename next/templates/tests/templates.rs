use functor_templates::Defs;
use functor_units::{parse, print, Names, Row};

const STD: &str = r#"
sym ?a.hat = ?a.attach(top, hat)
sym ?a.ac(?b) = ?a.attach(top, ?b)
sym ?a.bb = ?a.alphabet(bb)
sym ?a.sq = ?a.attach(top, square.deform(scale, 0.5))
type vec "a vector" = ?.attach(top, arrow, fit)
type est "an estimate" = ?.hat
type frame "a frame" = ?.alphabet(frak).alphabet(bold)
type marked "a marked point" = ?.ac(?m)
vec: v, F
frame: g
marked: p
"#;

fn defs(text: &str) -> Defs {
    Defs::parse(text, &Names::basic())
}

fn expand(d: &Defs, src: &str) -> String {
    let p = parse(src, &Names::basic());
    let units = p.row.units.iter().map(|u| d.expand_unit(u)).collect();
    print(&Row {
        units,
        span: Default::default(),
    })
}

#[test]
fn the_standard_lines_are_clean() {
    let d = defs(STD);
    assert!(d.diags.is_empty(), "{:?}", d.diags);
}

#[test]
fn op_templates_expand() {
    let d = defs(STD);
    for (src, out) in [
        ("x.hat", "x.attach(top, hat)"),
        ("x.ac(dot)", "x.attach(top, dot)"),
        ("R.bb", "R.alphabet(bb)"),
        ("x.hat.bb", "x.attach(top, hat).alphabet(bb)"),
        ("x.hat_1^2", "x.attach(top, hat)_1^2"),
        ("x.sq", "x.attach(top, square.deform(scale, 0.5))"),
        ("x.ac", "x.attach(top, ?b)"),
        ("x.attach(top, y.hat)", "x.attach(top, y.hat)"),
    ] {
        assert_eq!(expand(&d, src), out, "{src}");
    }
}

#[test]
fn members_get_their_type() {
    let d = defs(STD);
    for (src, out) in [
        ("v", "v.attach(top, arrow, fit)"),
        ("g", "g.alphabet(frak).alphabet(bold)"),
        ("x.est", "x.attach(top, hat)"),
        ("p", "p.attach(top, ?m)"),
        ("p.marked(dot)", "p.attach(top, dot)"),
        ("x.marked(dot)", "x.attach(top, dot)"),
        ("v_1", "v.attach(top, arrow, fit)_1"),
        ("w", "w"),
    ] {
        assert_eq!(expand(&d, src), out, "{src}");
    }
}

#[test]
fn types_keep_meaning_words() {
    let d = defs(STD);
    assert_eq!(d.get("vec").unwrap().words.as_deref(), Some("a vector"));
    assert_eq!(d.get("marked").unwrap().params, vec!["m".to_string()]);
}

#[test]
fn bad_lines_say_why() {
    for (text, msg) in [
        ("sym ?a.loop = ?a.loop", "cannot use itself"),
        ("sym ?a.p = ?a.q\nsym ?a.q = ?a.p", "cannot use itself"),
        ("sym ?a.hat = ?a.attach(top, ?b)", "not on the left"),
        ("sym ?a/?b = ?c", "not on the left"),
        ("sym ?a ?b = ?a", "at least one fixed"),
        ("sym ?/?b = ?b", "bare `?`"),
        ("sym ?a.attach = ?a.group", "is a primitive"),
        (
            "sym ?a.h = ?a.group\nsym ?a.h = ?a.group",
            "already defined",
        ),
        ("vec: v", "no type `vec`"),
        ("sym ?a.h = ?a.group\nh: v", "not a type"),
        ("hello", "starts with"),
        ("type t = x.hat", "must start with `?`"),
    ] {
        let d = defs(text);
        assert!(
            d.diags.iter().any(|x| x.message.contains(msg)),
            "{text}: {:?}",
            d.diags
        );
    }
}

#[test]
fn fills_come_from_the_source() {
    let d = defs(STD);
    let p = parse("x.ac(dot)", &Names::basic());
    let e = d.effective(&p.row.units[0]);
    assert_eq!(e.len(), 1);
    assert_eq!(e[0].from_source, vec![false, true]);
    assert_eq!(
        e[0].op.args.as_ref().unwrap()[1].span,
        p.row.units[0].chain[0].args.as_ref().unwrap()[0].span
    );
}

#[test]
fn expansion_is_fast() {
    let d = defs(STD);
    let src = vec!["v + x.hat + p.marked(dot) + g_1"; 250].join(" + ");
    let p = parse(&src, &Names::basic());
    let t = std::time::Instant::now();
    for u in &p.row.units {
        std::hint::black_box(d.expand_unit(u));
    }
    let ms = t.elapsed().as_secs_f64() * 1e3;
    assert!(ms < 20.0, "{ms} ms for {} units", p.row.units.len());
}

const PAT: &str = r#"
sym ?(a)/?(b) = (?a; ?b).grid.attach(center, rule, fit)
sym d?f/d?x = (d ?f)/(d ?x)
sym d^?n?f/d?x^?n = (d^?n ?f)/(d ?x^?n)
"#;

fn groups(d: &Defs, src: &str) -> Vec<(usize, usize, Vec<String>)> {
    let p = parse(src, &Names::basic());
    d.match_row(&p.row.units)
        .into_iter()
        .map(|m| {
            let b = m
                .binds
                .iter()
                .map(|(n, b)| match b {
                    functor_templates::Bind::Unit(k, drop) => {
                        format!("{n}={}{}", k, if *drop { "!" } else { "" })
                    }
                    functor_templates::Bind::Nil => format!("{n}=nil"),
                    functor_templates::Bind::Slot(k, w) => format!("{n}={k}{w}"),
                    functor_templates::Bind::Run(a, e) => format!("{n}={a}..{e}"),
                })
                .collect();
            (m.start, m.end, b)
        })
        .collect()
}

#[test]
fn patterns_find_their_units() {
    let d = defs(PAT);
    assert!(d.diags.is_empty(), "{:?}", d.diags);
    assert_eq!(
        groups(&d, "a/b"),
        vec![(0, 3, vec!["a=0!".into(), "b=2!".into()])]
    );
    assert_eq!(
        groups(&d, "x + (a+b)/c"),
        vec![(2, 5, vec!["a=2!".into(), "b=4!".into()])]
    );
    assert_eq!(
        groups(&d, "/b"),
        vec![(0, 2, vec!["a=nil".into(), "b=1!".into()])]
    );
    assert_eq!(
        groups(&d, "a/"),
        vec![(0, 2, vec!["a=0!".into(), "b=nil".into()])]
    );
    assert_eq!(
        groups(&d, "d y/d x"),
        vec![(0, 5, vec!["f=1".into(), "x=4".into()])]
    );
    assert_eq!(
        groups(&d, "d/d"),
        vec![(0, 3, vec!["f=nil".into(), "x=nil".into()])]
    );
    assert_eq!(
        groups(&d, "d^2 y/d x^2"),
        vec![(0, 5, vec!["n=0^".into(), "f=1".into(), "x=4".into()])]
    );
    let g = groups(&d, "d^2 y/d x^3");
    assert_eq!(g[0].0, 0);
    assert!(
        !g[0].2.iter().any(|b| b.starts_with("f=")),
        "H7: different powers are not a derivative: {g:?}"
    );
    assert!(groups(&d, "a + b").is_empty());
}

#[test]
fn matching_is_fast() {
    let d = defs(PAT);
    let src = vec!["(a+b)/c + d y/d x + d^2 y/d x^2"; 100].join(" + ");
    let p = parse(&src, &Names::basic());
    let t = std::time::Instant::now();
    let m = d.match_row(&p.row.units);
    let ms = t.elapsed().as_secs_f64() * 1e3;
    assert_eq!(m.len(), 300);
    assert!(ms < 30.0, "{ms} ms for {} units", p.row.units.len());
}

const FN: &str = r#"
type fn "a function name" = ?.alphabet(up).role(func).attach(next, ?x)
fn: sin, tan
sym ?a.half(?b) = nil.join(?a.deform(scale, 0.6).deform(move, 0, 350), slash, ?b.deform(scale, 0.6))
"#;

fn expand_row(d: &Defs, src: &str) -> String {
    let p = parse(src, &Names::basic());
    print(&d.expand_row(&p.row))
}

#[test]
fn functions_take_the_next_unit() {
    let d = defs(FN);
    assert!(d.diags.is_empty(), "{:?}", d.diags);
    for (src, out) in [
        ("tan x", "tan.alphabet(up).role(func).attach(next, x)"),
        (
            "tan(x + 1)",
            "tan.alphabet(up).role(func).attach(next, (x + 1))",
        ),
        ("tan^2 x", "tan.alphabet(up).role(func).attach(next, x)^2"),
        ("tan", "tan.alphabet(up).role(func).attach(next, ?x)"),
        (
            "sin tan x",
            "sin.alphabet(up).role(func).attach(next, tan.alphabet(up).role(func).attach(next, x))",
        ),
        (
            "sin 2 x + 1",
            "sin.alphabet(up).role(func).attach(next, 2 x) + 1",
        ),
        (
            "sin x tan x",
            "sin.alphabet(up).role(func).attach(next, x) tan.alphabet(up).role(func).attach(next, x)",
        ),
        (
            "sin(x) y",
            "sin.alphabet(up).role(func).attach(next, (x)) y",
        ),
    ] {
        assert_eq!(expand_row(&d, src), out, "{src}");
    }
    let p = parse("tan x", &Names::basic());
    let u = &p.row.units[0];
    assert!(d.takes_next(u));
    assert_eq!(d.effective_ctx(u, true).len(), 2);
    assert_eq!(d.effective_ctx(u, false).len(), 3);
}

#[test]
fn a_template_can_start_with_a_glyph() {
    let d = defs(FN);
    assert_eq!(
        expand(&d, "1.half(2)"),
        ".join(1.deform(scale, 0.6).deform(move, 0, 350), slash, 2.deform(scale, 0.6))"
    );
    let d = defs("sym ?a.half(?b) = nil.join(?a, ?b)\nsym ?a.h2 = ?a.half(x)");
    assert!(
        d.diags
            .iter()
            .any(|x| x.message.contains("only be used directly")),
        "{:?}",
        d.diags
    );
}
