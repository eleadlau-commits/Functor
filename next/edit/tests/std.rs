use functor_edit::Editor;
use std::time::Instant;

const CORPUS: &[&str] = &[
    "x.hat + x.bar + x.dot + x.ddot + x.tilde + x.check + x.breve + x.ring",
    "v.arrow + v.harpoon + x.under + x.ac(dot) + y.sq + in.not",
    "z.circle + z.box",
    "R.bb^n + g.frak + F.script + C.cal + v.bold + d.up + x.sf + x.tt + x.it",
    "x.small + x.big + R.flip + R.flipv + x.turn(90) + integral.tall(2) + x.wide(2) + x.slant(10)",
    "1.half(2)",
    "sin(x) + cos^2(x) + tan(x + 1) + log_2(n) + ln(x) + exp(x) + arctan(y) + sinh(t)",
    "dim(V) + ker(f) + rank(A) + tr(A) + deg(p) + sgn(sigma) + arg(z)",
    "lim_(x to 0) f(x) + limsup_n a_n + max_i x_i + sup S + det A + gcd(a, b) + Pr(A)",
    "sum_(i=1)^n i + prod_k a_k + integral_0^1 f(x) d x + oint f + bigcup_i A_i + bigcap_i A_i + coprod_i X_i + bigoplus_i V_i + bigotimes_i V_i",
    "Hom(X, Y) + End V + Aut G + GL_n + SL_2 + Spec R + Ext^1 + Tor_1 + id_X + im f + coker f + Re z + Im z",
    "a mod n",
    "(a + b)/c + 1/(1 + 1/x)",
    "(d y)/(d x) + (d^2 y)/(d x^2) + (partial f)/(partial x) + d/d + d/(d x)",
    "rt(x + 1) + rt_3(x)",
    "(x + 1).paren + (x).brack + (x).brace + (u, v).angle",
    "abs(x) + norm(v) + fl(x) + ce(x) + abs(a + b) + norm(u - v) + abs((x))",
    "a | b + P(A | B)",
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
fn the_editor_writes_the_brackets() {
    for (keys, out) in [
        ("2x/3>", "(2x)/3"),
        ("a/b>", "a/b"),
        ("x+2y/3>+1", "x+(2y)/3+1"),
        ("sin 2x>", "sin(2x)"),
        ("sin x>/2>", "sin(x)/2"),
        ("sin (x+1)>>", "sin((x+1))"),
        ("sin x>", "sin(x)"),
        ("sinh", "sinh"),
        ("sin2>", "sin(2)"),
        ("sin(x)/2>", "sin(x)/2"),
        ("a = b c/d>", "a = (b c)/d"),
        ("f(x)/g(x)>", "f(x)/g(x)"),
        ("a/b>/c>", "(a/b)/c"),
        ("/b>", "b/()"),
        ("/a>>b>", "a/b"),
        ("x = /", "x = ()/()"),
    ] {
        let mut e = Editor::new("");
        for c in keys.chars() {
            if c == '>' {
                e.key("ArrowRight");
            } else {
                e.type_str(&c.to_string());
            }
        }
        assert_eq!(e.text(), out, "{keys}");
        assert_eq!(e.canonical(), out, "{keys}");
        assert!(
            e.diags()
                .iter()
                .all(|d| d.level == functor_units::Level::Info),
            "{keys}"
        );
    }
}

#[test]
fn typed_source_without_brackets_gets_a_note() {
    for (src, warns) in [
        ("sin 2x", true),
        ("2x/3", true),
        ("a b/c", true),
        ("1/2 x", true),
        ("sin x + 1", true),
        ("sin(x) + 1", false),
        ("sin (x)", true),
        ("sin(2x)/3", false),
        ("abs(sin(x)) + n!", false),
        ("x + (2y)/3", false),
        ("(d y)/(d x)", false),
        ("d y/d x", true),
    ] {
        let e = Editor::new(src);
        let w = e
            .diags()
            .iter()
            .any(|d| d.level != functor_units::Level::Error);
        assert_eq!(w, warns, "{src}");
    }
}

#[test]
fn canonical_drops_brackets_a_hole_does_not_need() {
    for (src, out) in [
        ("a/(b)", "a/b"),
        ("(x)/(y)", "x/y"),
        ("(sin(x))/2", "sin(x)/2"),
        ("(2x)/3", "(2x)/3"),
    ] {
        assert_eq!(Editor::new(src).canonical(), out, "{src}");
    }
}

#[test]
fn letters_after_a_function_name_stay_letters() {
    for word in ["tangle", "sine", "cost", "sinx"] {
        let mut e = Editor::new("");
        for c in word.chars() {
            e.type_str(&c.to_string());
        }
        assert_eq!(e.text(), word);
    }
    let mut e = Editor::new("");
    for c in "sin(x".chars() {
        e.type_str(&c.to_string());
    }
    assert_eq!(e.text(), "sin(x)");
}

#[test]
fn a_template_needs_its_full_shape() {
    let e = Editor::new("?a + b");
    assert!(!e.view(functor_edit::VIEW_BOXES).contains("class=\\\"hole"));
    let e = Editor::new("sin");
    assert!(e
        .diags()
        .iter()
        .all(|d| d.level == functor_units::Level::Info));
    assert_eq!(e.diags().len(), 1);
    assert!(!e.view(functor_edit::VIEW_BOXES).contains("class=\\\"hole"));
    let e = Editor::new("sin(x)");
    assert!(e.diags().is_empty());
    for src in ["a/", "/b", "x.ac", "x.hat()"] {
        let e = Editor::new(src);
        let html = e.view(functor_edit::VIEW_BOXES);
        assert!(!html.contains("class=\\\"hole"), "{src}");
    }
    for src in ["x.ac", "x.hat()", "x.turn"] {
        let html = Editor::new(src).view(functor_edit::VIEW_BOXES);
        assert!(html.contains("op gx err"), "{src}");
        assert!(
            Editor::new(src)
                .diags()
                .iter()
                .any(|d| d.level == functor_units::Level::Error),
            "{src}"
        );
    }
    for (src, top) in [("p", false), ("p.marked(dot)", true)] {
        let mut e = Editor::new(src);
        e.set_defs("type marked = ?.attach(top, ?m)\nmarked: p");
        let html = e.view(functor_edit::VIEW_BOXES);
        assert!(!html.contains("class=\\\"hole"), "{src}");
        assert_eq!(html.contains("top"), top, "{src}");
    }
    assert!(!Editor::new("a/b")
        .view(functor_edit::VIEW_BOXES)
        .contains("op gx err"));
}

#[test]
fn backspace_after_a_pair_removes_the_pair() {
    for (src, out) in [
        ("(b)", "b"),
        ("a + (b + c)", "a + b + c"),
        ("[a, b]", "a, b"),
        ("sin(x)", "sin(x)"),
        ("f(x)", "f(x)"),
    ] {
        let mut e = Editor::new(src);
        e.key("End");
        e.key("Backspace");
        assert_eq!(e.text(), out, "{src}");
        e.key("Undo");
        assert_eq!(e.text(), src, "{src}");
    }
}

#[test]
fn backspace_and_delete_never_move_the_caret_into_a_unit() {
    for (src, start, key, sel) in [
        ("x^2", false, "Backspace", "x^2"),
        ("x.ac(dot)", false, "Backspace", "x.ac(dot)"),
        ("x^2", true, "Delete", "x^2"),
        ("x^2 + 1", true, "Delete", "x^2"),
    ] {
        let mut e = Editor::new(src);
        e.key(if start { "Home" } else { "End" });
        e.key(key);
        assert_eq!(e.text(), src, "{src}");
        assert_eq!(e.selected_text(), sel, "{src}");
        e.key(key);
        assert!(!e.text().contains(sel), "{src}");
        e.key("Undo");
        assert_eq!(e.text(), src, "{src}");
    }
    for (src, out) in [("(b) + 1", "b + 1"), ("[b] + 1", "b + 1")] {
        let mut e = Editor::new(src);
        e.key("Home");
        e.key("Delete");
        assert_eq!(e.text(), out, "{src}");
    }
}

#[test]
fn tidy_never_joins_a_name_to_its_hole() {
    for src in ["rt(x)", "rt_3(x)", "a/(b)"] {
        let mut e = Editor::new(src);
        e.key("End");
        e.key("Home");
        assert_eq!(e.text(), if src == "a/(b)" { "a/b" } else { src }, "{src}");
    }
}

#[test]
fn a_sign_pair_is_one_unit() {
    let e = Editor::new("a != b");
    assert!(!e.stops().iter().any(|s| s.offset == 3));
    for (src, keys) in [
        ("a!=b", vec!["End", "ArrowLeft", "Backspace"]),
        ("a != b", vec!["Home", "ArrowRight", "Delete"]),
    ] {
        let mut e = Editor::new(src);
        for k in keys {
            e.key(k);
        }
        assert_eq!(e.text(), "a b", "{src}");
    }
}

#[test]
fn deleting_the_last_unit_of_a_hole_leaves_its_box() {
    for (src, keys, out) in [
        ("a/b", vec!["End", "Backspace"], "a/()"),
        ("a/b", vec!["Home", "Delete"], "()/b"),
        ("abs(a)/b", vec!["End", "Backspace"], "abs(a)/()"),
    ] {
        let mut e = Editor::new(src);
        for k in keys {
            e.key(k);
        }
        assert_eq!(e.text(), out, "{src}");
    }
}

#[test]
fn units_with_parts_or_ops_are_selected_first_from_both_sides() {
    for u in ["x.hat", "R.bb", "x^2", "sin(x)", "f(x)", "sin^2(x)"] {
        let src = format!("{u} + 1");
        let mut e = Editor::new(&src);
        e.key("Home");
        e.key("Delete");
        assert_eq!(e.selected_text(), u, "Delete {u}");
        let src = format!("1 + {u}");
        let mut e = Editor::new(&src);
        e.key("End");
        e.key("Backspace");
        let want = if u.contains('.') { "" } else { u };
        assert_eq!(e.selected_text(), want, "Backspace {u}");
    }
}

#[test]
fn canonical_puts_one_space_between_product_units() {
    for (src, out) in [
        ("sin(x)y", "sin(x) y"),
        ("(a)(b)", "(a) (b)"),
        ("x_1y", "x_1 y"),
        ("2x", "2x"),
        ("f(x)", "f(x)"),
        ("a+b", "a+b"),
    ] {
        assert_eq!(Editor::new(src).canonical(), out, "{src}");
    }
}

#[test]
fn fences_are_calls_and_bars_are_signs() {
    for (src, tpl) in [
        ("abs(x)", true),
        ("norm(v)", true),
        ("fl(x/2)", true),
        ("abs x", false),
        ("abs (x)", false),
        ("|a + b|", false),
        ("a | b", false),
    ] {
        let html = Editor::new(src).view(functor_edit::VIEW_BOXES);
        assert_eq!(html.contains("tpl"), tpl, "{src}");
    }
}

#[test]
fn large_operators_put_limits_under_and_integrals_at_the_side() {
    for (src, under) in [
        ("lim_(x -> 0) f(x)", true),
        ("sum_(i=1)^n i", true),
        ("bigcup_i A_i", true),
        ("integral_0^1 f", false),
        ("oint_C f", false),
        ("lim.role(large, side)_n", false),
        ("x_1", false),
        ("sin^2(x)", false),
    ] {
        let html = Editor::new(src).view(functor_edit::VIEW_BOXES);
        assert_eq!(html.contains("limu"), under, "{src}");
    }
}

#[test]
fn a_root_index_sits_on_the_radical() {
    let html = Editor::new("rt_3(x + 1)").view(functor_edit::VIEW_BOXES);
    assert!(html.contains("radsign"));
    assert!(html.contains("att rad"));
    let plain = Editor::new("rt(x)").view(functor_edit::VIEW_BOXES);
    assert!(plain.contains("att rad"));
}

#[test]
fn cd_draws_arrows_between_named_cells() {
    let src = "(A, B; C, D).cd(A ->^f B, A ->_g C, B ->^h D, C ->_k D)";
    let html = Editor::new(src).view(functor_edit::VIEW_BOXES);
    assert!(html.contains("cdg"), "{html}");
    assert!(!html.contains("cn err"), "{html}");
    assert!(html.contains("&quot;f&quot;:[0,0],&quot;t&quot;:[0,1],&quot;k&quot;:&quot;to&quot;,&quot;a&quot;:&quot;f&quot;"), "{html}");
    for bad in ["(A, A; B, C).cd(A -> B)", "(A, B).cd(A -> Z)", "(A, B).cd(A B)"] {
        let html = Editor::new(bad).view(functor_edit::VIEW_BOXES);
        assert!(html.contains("cn err"), "{bad}");
    }
    let ok = Editor::new("(A, A; B, C).cd(1.1 -> 1.2, 1.1 mapsto B, B = C)").view(functor_edit::VIEW_BOXES);
    assert!(!ok.contains("cn err"));
}

#[test]
fn brackets_before_an_operation_go_when_the_caret_leaves() {
    let mut e = Editor::new("");
    for k in ["(", "x", "ArrowRight", ".", "h", "a", "t"] {
        e.key(k);
    }
    assert_eq!(e.text(), "(x).hat");
    e.key("Home");
    assert_eq!(e.text(), "x.hat");
    e.key("Undo");
    assert_eq!(e.text(), "(x).hat");
    let html = Editor::new("(a + b).hat").view(functor_edit::VIEW_BOXES);
    assert!(html.contains("br hid"));
    let html = Editor::new("((a + b)).hat").view(functor_edit::VIEW_BOXES);
    assert_eq!(html.matches("br hid").count(), 2);
}
