use functor_units::{parse, plain, print, Base, Body, Level, Names};

fn canon(src: &str) -> String {
    print(&parse(src, &Names::basic()).row)
}

fn round(src: &str) {
    let names = Names::basic();
    let t0 = parse(src, &names);
    let s1 = print(&t0.row);
    let t1 = parse(&s1, &names);
    let s2 = print(&t1.row);
    assert_eq!(s1, s2, "printing is not stable for {src:?}");
    assert_eq!(
        plain(&t0.row),
        plain(&t1.row),
        "tree changed for {src:?} -> {s1:?}"
    );
}

const SPEC: &[&str] = &[
    "x_1^2",
    "((29).group)^(t h)",
    "x_",
    "_6",
    "_",
    "",
    "nil",
    "tan(x + 1)",
    "tan x",
    "tan^2 x",
    "x_12",
    "x_1 2",
    "x_(i j)",
    "(t h).group",
    "(a + b).hat",
    "(a, b; c, d)",
    "(a, b; c, d).mat",
    "(x, x ge 0; -x, x lt 0).cases",
    "x.hat.bar",
    "x.attach(top, dot)",
    "x.attach(around, circle, fit)",
    "in.attach(center, slash)",
    "R.alphabet(bb)",
    "integral.join(integral, integral)",
    "?a.sq",
    "?a.ac?b",
    "6+#",
    "6+(#)#",
    "d/d",
    "dy/dx",
    "d^2 y/d x^2",
    "I_\"st\"",
    "I_(st)",
    "integral_r",
    "m.frak()",
    "x.ac(6)7",
    "[a, b)",
    "(A, B; C, D).grid.connect(1.1, 1.2, to^f)",
    "lim_(n to infty) a_n",
    "sum_(k = 1)^n k",
    "x_(a; b)",
    "\"if\" x gt 0",
    "nil.sq",
    "f(x, y)",
    "{x}",
    "x'",
];

#[test]
fn spec_examples_round_trip() {
    for s in SPEC {
        round(s);
    }
}

#[test]
fn numbers_are_one_unit() {
    let p = parse("x_12", &Names::basic());
    let u = &p.row.units[0];
    match u.sub.as_ref().unwrap() {
        Body::Row(r) => assert_eq!(r.units[0].base, Base::Number("12".into())),
        _ => panic!(),
    }
}

#[test]
fn empty_slots_are_nil() {
    let p = parse("x_", &Names::basic());
    match p.row.units[0].sub.as_ref().unwrap() {
        Body::Row(r) => assert!(r.units.is_empty()),
        _ => panic!(),
    }
    let p = parse("_6", &Names::basic());
    assert_eq!(p.row.units[0].base, Base::Nil);
}

#[test]
fn letter_runs_split_with_warning() {
    let p = parse("dx", &Names::basic());
    assert_eq!(p.row.units.len(), 2);
    assert_eq!(p.diags[0].level, Level::Warning);
    assert_eq!(canon("dx"), "d x");
}

#[test]
fn names_stay_one_unit() {
    let p = parse("integral_r", &Names::basic());
    assert_eq!(p.row.units.len(), 1);
    assert_eq!(p.row.units[0].base, Base::Name("integral".into()));
}

#[test]
fn function_bracket_stays_glued() {
    assert_eq!(canon("tan(x+1)"), "tan(x+1)");
    assert_eq!(canon("f (x)"), "f (x)");
}

#[test]
fn script_groups_have_no_brackets() {
    assert_eq!(canon("x_(1)"), "x_1");
    assert_eq!(canon("x_((a))"), "x_((a))");
}

#[test]
fn repairs_are_canonical() {
    assert_eq!(canon("(a"), "(a)");
    assert_eq!(canon("\"st"), "\"st\"");
    assert!(parse("x.>", &Names::basic())
        .diags
        .iter()
        .any(|d| d.level == Level::Error));
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn pick<'a>(&mut self, list: &[&'a str]) -> &'a str {
        list[(self.next() % list.len() as u64) as usize]
    }
}

const PIECES: &[&str] = &[
    "a", "b", "x", "y", "ab", "dx", "alpha", "sum", "integral", "nil", "12", "3.5", "0", "+", "-",
    "=", ",", ";", "(", ")", "[", "]", "{", "}", "_", "^", ".", ".hat", ".x2", ".attach(", "top",
    "?a", "?", "\"st\"", "\"", "|", "'", ">", "#", " ", " ", "  ", "/", "é", "\t",
];

#[test]
fn ten_thousand_random_inputs_round_trip() {
    let runs: usize = std::env::var("FUNCTOR_FUZZ")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10_000);
    let seed: u64 = std::env::var("FUNCTOR_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0x9e3779b97f4a7c15);
    let mut rng = Rng(seed);
    for _ in 0..runs {
        let n = (rng.next() % 24) as usize;
        let src: String = (0..n).map(|_| rng.pick(PIECES)).collect();
        round(&src);
    }
}
