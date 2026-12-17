use functor_edit::Editor;
use std::time::Instant;

const CORPUS: &[&str] = &[
    "x.hat + x.bar + x.dot + x.ddot + x.tilde + x.check + x.breve + x.ring",
    "v.arrow + v.harpoon + x.under + x.ac(dot) + y.sq + in.not",
    "z.circle + z.box",
    "R.bb^n + g.frak + F.script + C.cal + v.bold + d.up + x.sf + x.tt + x.it",
    "x.small + x.big + R.flip + R.flipv + x.turn(90) + integral.tall(2) + x.wide(2) + x.slant(10)",
    "1.half(2)",
    "sin x + cos^2 x + tan(x + 1) + log_2 n + ln x + exp x + arctan y + sinh t",
    "dim V + ker f + rank A + tr A + deg p + sgn sigma + arg z",
    "lim_(x to 0) f(x) + limsup_n a_n + max_i x_i + sup S + det A + gcd(a, b) + Pr(A)",
    "sum_(i=1)^n i + prod_k a_k + integral_0^1 f(x) d x + oint f + bigcup_i A_i + bigcap_i A_i + coprod_i X_i + bigoplus_i V_i + bigotimes_i V_i",
    "Hom(X, Y) + End V + Aut G + GL_n + SL_2 + Spec R + Ext^1 + Tor_1 + id_X + im f + coker f + Re z + Im z",
    "a mod n",
    "(a + b)/c + 1/(1 + 1/x)",
    "d y/d x + d^2 y/d x^2 + partial f/partial x + partial^2 f/partial x^2",
    "rt(x + 1) + rt_3 x",
    "(x + 1).paren + (x).brack + (x).brace + (u, v).angle",
    "x.abs + v.norm + x.fl + x.ce + |x| + ||v||",
    "|a + b| + ||u - v|| + |a/b| + |sin x| + d f(x)/d x",
    "(a, b; c, d).mat + (a, b; c, d).bmat + (a, b; c, d).vmat",
    "(x, x > 0; -x, x <= 0).cases",
    "(n; k).ch",
    "a != b + a <= b + a >= b + f: A -> B",
    "approx + equiv + subset + cup + cap + mapsto + emptyset + prime + cdots + vdots + ddots",
    "theta.est + v.vec",
    "e^(i pi) + 1 = 0",
];

fn view(e: &Editor) -> String {
    e.view(7)
}

#[test]
fn std_covers_the_old_constructs() {
    let mut bad = Vec::new();
    for s in CORPUS {
        let e = Editor::new(s);
        for d in e.diags() {
            bad.push(format!("{s}: {}", d.text));
        }
        let v = view(&e);
        if v.contains("gx err") {
            let i = v.find("gx err").unwrap();
            bad.push(format!("{s}: {}", &v[i..(i + 160).min(v.len())]));
        }
    }
    for b in &bad {
        eprintln!("{b}");
    }
    assert!(bad.is_empty(), "{} problems", bad.len());
}

#[test]
fn std_costs_little() {
    let t = Instant::now();
    let e = Editor::new("");
    let load = t.elapsed();
    let text = CORPUS.join(" + ");
    let mut e2 = Editor::new(&text);
    let t = Instant::now();
    for _ in 0..20 {
        e2.type_str("x");
        let _ = view(&e2);
    }
    let per_key = t.elapsed() / 20;
    eprintln!(
        "std load {load:?}, per key on {} chars: {per_key:?}",
        text.len()
    );
    drop(e);
    assert!(load.as_millis() < 200);
}

#[test]
fn canonical_shows_the_grouping() {
    for (src, out) in [
        ("sin 2x", "sin(2x)"),
        ("sin 2 pi x + 1", "sin(2 pi x) + 1"),
        ("sin x/2", "(sin x)/2"),
        ("sin x/sin y", "(sin x)/(sin y)"),
        ("sin |x|", "sin(|x|)"),
        ("sin x cos x", "sin x cos x"),
        ("f (x)/g (x)", "f(x)/g(x)"),
        ("2x/3", "(2x)/3"),
        ("1/2 x", "1/(2 x)"),
        ("x + 2y/3", "x + (2y)/3"),
        ("|a + b|", "|(a + b)|"),
        ("||u - v||", "||(u - v)||"),
        ("rt 2x + 1", "rt(2x) + 1"),
        ("lim_(x to 0) (sin x)/x", "lim_(x to 0) (sin x)/x"),
        ("d y/d x + 1", "d y/d x + 1"),
        ("a_45", "a_45"),
    ] {
        let c = Editor::new(src).canonical();
        assert_eq!(c, out, "{src}");
        assert_eq!(Editor::new(&c).canonical(), c, "{src} is not stable");
    }
}
