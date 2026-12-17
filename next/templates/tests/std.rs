use functor_templates::{Defs, STD};
use functor_units::Names;

fn names() -> Names {
    let mut n = Names::basic();
    for x in [
        "ddot",
        "check",
        "breve",
        "ring",
        "harpoon",
        "langle",
        "rangle",
        "vbar",
        "dvbar",
        "lfloor",
        "rfloor",
        "lceil",
        "rceil",
        "ne",
        "coprod",
        "oint",
        "bigcup",
        "bigcap",
        "bigoplus",
        "bigotimes",
    ] {
        n.add(x);
    }
    for m in Defs::member_names(STD) {
        n.add(&m);
    }
    n
}

#[test]
fn std_has_no_errors() {
    let d = Defs::with_std("", &names());
    let lines: Vec<&str> = STD.lines().collect();
    for x in &d.std_diags {
        eprintln!("std line {}: {} | {}", x.line + 1, x.message, lines[x.line]);
    }
    assert!(d.std_diags.is_empty());
}

#[test]
fn user_lines_override_the_std() {
    let n = names();
    let d = Defs::with_std(
        "sym ?a.hat = ?a.attach(top, tilde)\nfn: f\nsym ?a.hat = ?a.bar",
        &n,
    );
    assert_eq!(d.diags.len(), 1);
    assert_eq!(d.diags[0].line, 2);
    assert!(
        d.diags[0].message.contains("line 1"),
        "{}",
        d.diags[0].message
    );
    let t = d.get("hat").unwrap();
    assert_eq!(t.line, STD.trim_end().lines().count());
    let d = Defs::with_std("type mine \"mine\" = ?.bold\nmine: sin", &n);
    assert!(
        d.diags.is_empty(),
        "{:?}",
        d.diags.iter().map(|x| &x.message).collect::<Vec<_>>()
    );
    let u = functor_units::parse("sin", &n).row.units[0].clone();
    assert_eq!(d.type_of(&u.base).unwrap().name, "mine");
}

#[test]
fn sign_pairs_become_one_sign() {
    let n = names();
    let d = Defs::with_std("", &n);
    let row = functor_units::parse("a != b", &n).row;
    let m = d.match_row(&row.units);
    assert_eq!(m.len(), 1);
    assert_eq!((m[0].start, m[0].end), (1, 3));
    assert_eq!(functor_units::print(m[0].rhs), "ne");
}

#[test]
fn brackets_before_an_operation_are_syntax() {
    let n = names();
    let d = Defs::with_std("", &n);
    for (src, drop) in [
        ("(x + 1).paren", true),
        ("(x + 1).hat", true),
        ("(lim).role(ord)", true),
        ("(x + 1)^2", false),
        ("(x + 1)", false),
    ] {
        let u = &functor_units::parse(src, &n).row.units[0];
        assert_eq!(d.drops_brackets(u), drop, "{src}");
    }
    let canon = |s: &str| functor_units::print(&d.canonical(&functor_units::parse(s, &n).row));
    assert_eq!(canon("(x).hat"), "x.hat");
    assert_eq!(canon("(x.bb).hat^2"), "x.bb.hat^2");
    assert_eq!(canon("((x y)).hat"), "((x y)).hat");
    assert_eq!(canon("(x y).hat"), "(x y).hat");
    assert_eq!(canon("a(x).hat"), "a(x).hat");
}

#[test]
fn a_hole_between_two_anchors_takes_the_run() {
    let n = names();
    let d = Defs::with_std("sym |?(a)| = ?a.abs\nsym ||?(a)|| = ?a.norm", &n);
    let cases = [
        ("|a + b|", 0, 5, "abs"),
        ("||u - v||", 0, 7, "norm"),
        ("|a| + |b|", 0, 3, "abs"),
        ("f(x)/g(x)", 0, 5, "grid"),
        ("sin(x)/2", 0, 4, "grid"),
        ("f (x)/g (x)", 1, 4, "grid"),
    ];
    for (src, start, end, op) in cases {
        let row = functor_units::parse(src, &n).row;
        let m = d.match_row(&row.units);
        assert!(!m.is_empty(), "{src}");
        assert_eq!((m[0].start, m[0].end), (start, end), "{src}");
        assert!(functor_units::print(m[0].rhs).contains(op), "{src}");
    }
    let row = functor_units::parse("|a + b", &n).row;
    assert!(d.match_row(&row.units).is_empty());
    let d = Defs::with_std("", &n);
    let row = functor_units::parse("|a + b|", &n).row;
    assert!(d.match_row(&row.units).is_empty());
}
