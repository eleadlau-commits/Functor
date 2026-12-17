use functor_edit::{Cont, Editor};
use functor_units::{parse, plain, Names};

fn typed(s: &str) -> Editor {
    let mut e = Editor::new("");
    e.type_str(s);
    e
}

fn keys(e: &mut Editor, ks: &[&str]) {
    for k in ks {
        e.key(k);
    }
}

fn same_tree(a: &str, b: &str) -> bool {
    let n = Names::basic();
    plain(&parse(a, &n).row) == plain(&parse(b, &n).row)
}

#[test]
fn typing_gives_the_tree_of_the_text() {
    for (keys, text) in [
        ("x^2+1", "x^(2+1)"),
        ("sin(x)", "sin(x)"),
        ("integral_0^1", "integral_0^1"),
        ("a_12", "a_(12)"),
        ("x.hat", "x.hat"),
        ("?a+?b", "?a + ?b"),
        ("\"st", "\"st\""),
    ] {
        let e = typed(keys);
        assert!(same_tree(e.text(), text), "{keys}: got `{}`", e.text());
    }
}

#[test]
fn r1_units_are_atomic() {
    let mut e = typed("integral");
    assert_eq!(e.text(), "integral");
    keys(&mut e, &["ArrowLeft", "ArrowRight"]);
    e.type_str("t");
    assert_eq!(e.text(), "integral t");
    let mut e = Editor::new("integral_r");
    keys(&mut e, &["Home"]);
    e.type_str("t");
    assert_eq!(e.text(), "t integral_r");
    let mut e = Editor::new("s+in");
    keys(&mut e, &["Home", "ArrowRight", "ArrowRight", "Backspace"]);
    assert_eq!(e.text(), "s in");
}

#[test]
fn r2_no_caret_between_base_and_slots() {
    let e = Editor::new("integral_r");
    for s in e.stops() {
        assert!(
            s.offset != 8 || s.depth != 0,
            "stop between integral and _r"
        );
    }
    let e = Editor::new("x.hat_1^2");
    let top: Vec<usize> = e
        .stops()
        .iter()
        .filter(|s| s.depth == 0)
        .map(|s| s.offset)
        .collect();
    assert_eq!(top, vec![0, 9]);
}

#[test]
fn r4_one_undo_reverses_one_change() {
    let mut e = Editor::new("x");
    e.type_str("_");
    e.type_str("1");
    e.type_str("2");
    assert_eq!(e.text(), "x_(12)");
    e.key("Undo");
    assert_eq!(e.text(), "x_");
    e.key("Undo");
    assert_eq!(e.text(), "x");
    e.key("Redo");
    assert_eq!(e.text(), "x_");
    let mut e = typed("a+integral");
    e.key("Undo");
    assert_eq!(e.text(), "a+");
}

#[test]
fn r5_brackets_have_places_inside_and_outside() {
    let e = Editor::new("I_(st)");
    let offs: Vec<(usize, usize)> = e.stops().iter().map(|s| (s.offset, s.depth)).collect();
    assert_eq!(offs, vec![(0, 0), (3, 1), (4, 1), (5, 1), (6, 0)]);
    let e = Editor::new("(a+b)");
    let offs: Vec<(usize, usize)> = e.stops().iter().map(|s| (s.offset, s.depth)).collect();
    assert_eq!(offs, vec![(0, 0), (1, 1), (2, 1), (3, 1), (4, 1), (5, 0)]);
    let mut e = typed("(a");
    e.type_str(")");
    assert_eq!(e.text(), "(a)");
    assert_eq!((e.caret().offset, e.caret().depth), (3, 0));
}

#[test]
fn r6_quote_opens_a_text_box() {
    let mut e = typed("I_\"st");
    assert_eq!(e.text(), "I_\"st\"");
    assert!(matches!(e.stops()[e.index()].cont, Cont::Text { .. }));
    e.type_str("\"");
    assert_eq!((e.caret().offset, e.caret().depth), (6, 1));
    let mut e = Editor::new("I_\"st\"");
    keys(&mut e, &["ArrowLeft", "ArrowLeft", "ArrowLeft"]);
    e.type_str("x");
    assert_eq!(e.text(), "I_\"sxt\"");
}

#[test]
fn r7_empty_brackets_on_an_operation_are_an_error() {
    let e = Editor::new("m.frak()");
    assert!(e.diags().iter().any(|d| d.text.contains("no input")));
    let mut e = Editor::new("m.frak()");
    keys(&mut e, &["ArrowLeft", "Backspace"]);
    assert_eq!(e.text(), "m.frak");
}

#[test]
fn backspace_deletes_whole_units() {
    let mut e = Editor::new("a+integral");
    e.key("Backspace");
    assert_eq!(e.text(), "a+");
    let mut e = Editor::new("x.hat");
    e.key("Backspace");
    assert_eq!(e.text(), "x");
    let mut e = Editor::new("x_1");
    e.key("Backspace");
    assert_eq!(e.text(), "x_1");
    assert_eq!(e.selected_text(), "x_1");
    e.key("Backspace");
    assert_eq!(e.text(), "");
    let mut e = Editor::new("x_1");
    keys(&mut e, &["ArrowLeft", "Backspace"]);
    assert_eq!(e.text(), "x_");
    let mut e = Editor::new("\"\"");
    keys(&mut e, &["ArrowLeft", "Backspace"]);
    assert_eq!(e.text(), "");
    let mut e = typed("(");
    e.key("Backspace");
    assert_eq!(e.text(), "");
}

#[test]
fn spaces_land_where_typed() {
    let e = typed("f(x) d x + ?a");
    assert_eq!(e.text(), "f(x) d x + ?a");
    let mut e = typed("a ");
    e.key("Backspace");
    assert_eq!(e.text(), "a");
}

#[test]
fn right_arrow_leaves_a_script() {
    let mut e = typed("x^2");
    e.key("ArrowRight");
    e.type_str("+1");
    assert_eq!(e.text(), "x^2+1");
}

#[test]
fn scripts_and_holes() {
    let e = typed("x_^");
    assert_eq!(e.text(), "x_^");
    let mut e = typed("x_1");
    e.type_str("^2");
    assert_eq!(e.text(), "x_1^2");
    let e = typed("6+#");
    assert!(same_tree(e.text(), "6+#"));
    let mut e = typed("x_1");
    e.type_str(" y");
    assert_eq!(e.text(), "x_1 y");
}

#[test]
fn every_text_keeps_its_stops_in_order() {
    for src in [
        "",
        "x",
        "x_^",
        "(a, b; c, d)",
        "f.attach(top, ?a)",
        "\"ab\"_1",
        "((x))^2",
        "a b c",
        "x.f()",
    ] {
        let e = Editor::new(src);
        let s = e.stops();
        assert!(!s.is_empty(), "{src}");
        for w in s.windows(2) {
            assert!(w[0].offset <= w[1].offset, "{src}: {:?}", s);
            assert!(
                (w[0].offset, w[0].depth) != (w[1].offset, w[1].depth),
                "{src}"
            );
        }
    }
}

#[test]
fn random_keys_never_break_the_editor() {
    let n: usize = std::env::var("FUNCTOR_FUZZ")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3000);
    let mut seed: u64 = std::env::var("FUNCTOR_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(7);
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let pool = [
        "a",
        "x",
        "s",
        "i",
        "n",
        "1",
        "2",
        "_",
        "^",
        "(",
        ")",
        "[",
        "]",
        "{",
        "}",
        ",",
        ";",
        ".",
        "?",
        "\"",
        " ",
        "+",
        "=",
        "é",
        "α",
        "ArrowLeft",
        "ArrowRight",
        "Home",
        "End",
        "Backspace",
        "Backspace",
        "Undo",
        "Redo",
    ];
    for _ in 0..n {
        let mut start = String::new();
        for _ in 0..(next() % 6) {
            start.push_str(pool[(next() % 25) as usize]);
        }
        let mut e = Editor::new(&start);
        let first = e.text().to_string();
        let mut edits = 0;
        for _ in 0..(next() % 30) {
            let k = pool[(next() % pool.len() as u64) as usize];
            if k == "Undo" || k == "Redo" {
                continue;
            }
            let before = e.text().to_string();
            e.key(k);
            if e.text() != before {
                edits += 1;
            }
            let c = e.caret();
            assert!(
                e.stops()
                    .iter()
                    .any(|s| s.offset == c.offset && s.depth == c.depth),
                "caret off the stops after {k:?} in {:?}",
                e.text()
            );
            let _ = e.view(7);
        }
        for _ in 0..edits + 1 {
            e.key("Undo");
        }
        assert_eq!(e.text(), first);
    }
}

#[test]
fn a_matrix_can_be_deleted() {
    let mut e = Editor::new("(a, b; c, d).mat");
    for _ in 0..40 {
        e.key("Backspace");
    }
    assert_eq!(e.text(), "");
}

#[test]
fn ctrl_arrows_jump_between_empty_boxes() {
    let mut e = Editor::new("x_^ + ?a + nil + ()");
    e.key("Home");
    let mut seen = Vec::new();
    for _ in 0..6 {
        e.key("CtrlArrowRight");
        seen.push(e.caret().offset);
    }
    assert_eq!(seen, vec![2, 3, 5, 10, 18, 18]);
    e.key("CtrlArrowLeft");
    assert_eq!(e.caret().offset, 10);
}

#[test]
fn alt_arrows_jump_over_whole_units() {
    let mut e = Editor::new("integral_(?a)^(?b) (x^2 + 1) d x + nil");
    e.key("Home");
    let mut seen = Vec::new();
    for _ in 0..6 {
        e.key("AltArrowRight");
        seen.push(e.caret().offset);
    }
    assert_eq!(seen, vec![18, 28, 30, 32, 34, 38]);
    e.key("AltArrowLeft");
    assert_eq!(e.caret().offset, 34);
}

#[test]
fn selection_holds_whole_units() {
    let mut e = Editor::new("a + x_1^2 + b");
    keys(
        &mut e,
        &[
            "Home",
            "AltArrowRight",
            "AltArrowRight",
            "ArrowRight",
            "ArrowRight",
        ],
    );
    assert_eq!(e.caret().depth, 1);
    keys(
        &mut e,
        &["ShiftArrowRight", "ShiftArrowRight", "ShiftArrowRight"],
    );
    assert_eq!(e.selected_text(), "x_1^2");
    let mut e = Editor::new("a + b + c");
    keys(
        &mut e,
        &["Home", "ShiftAltArrowRight", "ShiftAltArrowRight"],
    );
    assert_eq!(e.selected_text(), "a +");
    e.key("Backspace");
    assert_eq!(e.text(), "b + c");
    e.key("Undo");
    assert_eq!(e.text(), "a + b + c");
}

#[test]
fn select_all_grows_outward() {
    let mut e = Editor::new("f + (a + b)^2");
    keys(&mut e, &["End", "ArrowLeft", "ArrowLeft", "ArrowLeft"]);
    e.key("SelectAll");
    assert_eq!(e.selected_text(), "a + b");
    e.key("SelectAll");
    assert_eq!(e.selected_text(), "(a + b)^2");
    e.key("SelectAll");
    assert_eq!(e.selected_text(), "f + (a + b)^2");
    e.key("y");
    assert_eq!(e.text(), "y");
}

#[test]
fn cut_and_paste_keep_units_whole() {
    let mut e = Editor::new("a + integral");
    keys(&mut e, &["Home", "ShiftAltArrowRight"]);
    let t = e.cut();
    assert_eq!(t, "a");
    keys(&mut e, &["End"]);
    e.paste(&t);
    assert_eq!(e.text(), "+ integral a");
    let mut e = Editor::new("x_1");
    keys(&mut e, &["ArrowLeft"]);
    e.paste("23");
    assert_eq!(e.text(), "x_(123)");
}

#[test]
fn home_and_end_go_out_one_level_per_press() {
    let mut e = Editor::new("a + (b + c_1)");
    keys(&mut e, &["ArrowLeft", "ArrowLeft"]);
    assert_eq!(e.caret().depth, 2);
    e.key("End");
    assert_eq!(e.caret().depth, 1);
    e.key("End");
    assert_eq!((e.caret().offset, e.caret().depth), (13, 0));
}

#[test]
fn delete_removes_the_next_unit() {
    let mut e = Editor::new("a + b");
    e.key("Home");
    e.key("Delete");
    assert_eq!(e.text(), "+ b");
}

#[test]
fn empty_inputs_can_be_deleted() {
    let mut e = Editor::new("x.attach(,,)");
    for _ in 0..10 {
        e.key("Backspace");
    }
    assert_eq!(e.text(), "");
    let mut e = Editor::new("x.f(a, , b)");
    keys(
        &mut e,
        &["ArrowLeft", "ArrowLeft", "ArrowLeft", "Backspace"],
    );
    assert_eq!(e.text(), "x.f(a, b)");
}

#[test]
fn fixed_values_are_atomic() {
    let e = Editor::new("lim.attach(under, x to 0)");
    assert!(
        e.stops().iter().all(|s| s.offset < 11 || s.offset > 16),
        "no caret place in `under`"
    );
    let mut e = Editor::new("lim.attach(under, x)");
    keys(&mut e, &["ArrowLeft", "Backspace", "Backspace"]);
    assert_eq!(e.text(), "lim");
    let mut e = Editor::new("lim.attach(under, x)");
    e.set_value(3, 0, "over");
    assert_eq!(e.text(), "lim.attach(over, x)");
    e.key("Undo");
    assert_eq!(e.text(), "lim.attach(under, x)");
    let mut e = Editor::new("f.role(func)");
    e.key("Backspace");
    assert_eq!(e.text(), "f");
    let mut e = Editor::new("x.attach(top, arrow, fit)");
    e.set_value(1, 2, "");
    assert_eq!(e.text(), "x.attach(top, arrow)");
}

#[test]
fn digits_join_a_number_and_letters_fill_nil() {
    let mut e = Editor::new("x_(12) + 5");
    e.key("End");
    e.type_str("6");
    assert_eq!(e.text(), "x_(12) + 56");
    let mut e = Editor::new("_i");
    e.key("Home");
    e.type_str("T");
    assert_eq!(e.text(), "T_i");
    let mut e = Editor::new(".hat");
    e.key("Home");
    e.type_str("x");
    assert_eq!(e.text(), "x.hat");
    let mut e = Editor::new("nil_(?i)");
    e.key("Home");
    e.type_str("a");
    assert_eq!(e.text(), "a_(?i)");
    let mut e = Editor::new("x.f2");
    e.type_str("3");
    assert_eq!(e.text(), "x.f2 3");
}

#[test]
fn drawn_glyphs_are_one_unit() {
    let e = Editor::new("a + to.deform(wide, 3)");
    assert!(
        e.stops().iter().all(|s| s.depth == 0),
        "no caret place inside a drawn glyph"
    );
    let mut e = Editor::new("a + to.deform(wide, 3)");
    keys(&mut e, &["End", "Backspace"]);
    assert_eq!(e.text(), "a +");
    let e = Editor::new("to.deform(zap, 3)");
    assert!(
        e.stops().iter().any(|s| s.depth > 0),
        "a bad glyph stays open to fix"
    );
    let e = Editor::new("x.attach(top, y).deform(scale, 2)");
    assert!(e.stops().iter().any(|s| s.depth > 0));
}

#[test]
fn templates_draw_but_keep_the_text() {
    let defs = "sym ?a.hat = ?a.attach(top, hat)\nsym ?a.ac(?b) = ?a.attach(top, ?b)\ntype vec \"a vector\" = ?.attach(top, arrow, fit)\nvec: v";
    let mut e = Editor::new("x.ac(dot) + v");
    e.set_defs(defs);
    assert!(
        e.stops().iter().any(|s| s.depth == 1 && s.offset == 5),
        "caret inside the filled hole"
    );
    let html = e.view(functor_edit::VIEW_BOXES);
    assert!(html.contains("att"), "drawn as attach");
    let mut e = Editor::new("x.hat");
    e.set_defs(defs);
    assert!(e.stops().iter().all(|s| s.depth == 0));
    keys(&mut e, &["End", "Backspace"]);
    assert_eq!(e.text(), "x");
    let mut e = Editor::new("a");
    e.set_defs("sym ?a.loop = ?a.loop");
    assert!(e.view(0).contains("cannot use itself"));
}

const PATTERNS: &str = "sym ?(a)/?(b) = (?a; ?b).grid.attach(center, rule, fit)\nsym d?f/d?x = (d ?f)/(d ?x)\nsym d^?n?f/d?x^?n = (d^?n ?f)/(d ?x^?n)\nsym ?a.hat = ?a.attach(top, hat)";

#[test]
fn patterns_keep_the_same_caret_places() {
    for src in [
        "a/b",
        "(a+b)/c",
        "d y/d x",
        "d^2 y/d x^2",
        "()/b",
        "a/()",
        "d/d",
        "x + (a/b)/c",
        "x.hat/y",
        "|a + b|",
        "||u - v|| + |a/b|",
        "|sin x|",
        "a != b",
        "f(x)/g(x)",
        "sin(x)/2 + d f(x)/d x",
    ] {
        let mut plain = Editor::new(src);
        plain.set_std(false);
        let mut e = Editor::new(src);
        e.set_defs(PATTERNS);
        let a: Vec<_> = plain.stops().iter().map(|s| (s.offset, s.depth)).collect();
        let b: Vec<_> = e.stops().iter().map(|s| (s.offset, s.depth)).collect();
        assert_eq!(a, b, "{src}");
        let html = e.view(functor_edit::VIEW_BOXES);
        assert!(html.contains("tpl"), "{src}");
        for (k, _) in a.iter().enumerate() {
            assert!(
                html.contains(&format!("data-k=\\\"{k}\\\"")),
                "{src}: caret place {k} not drawn"
            );
        }
    }
}

#[test]
fn random_keys_with_templates_never_break() {
    let mut seed: u64 = 11;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let pool = [
        "a",
        "d",
        "|",
        "x",
        "y",
        "/",
        "^",
        "_",
        "2",
        "(",
        ")",
        " ",
        "+",
        ".",
        "h",
        "t",
        "ArrowLeft",
        "ArrowRight",
        "Backspace",
        "Home",
        "End",
    ];
    for _ in 0..1500 {
        let mut e = Editor::new("");
        e.set_defs(PATTERNS);
        for _ in 0..(next() % 25) {
            e.key(pool[(next() % pool.len() as u64) as usize]);
            let mut p = Editor::new(e.text());
            p.set_std(false);
            let a: Vec<_> = p.stops().iter().map(|s| (s.offset, s.depth)).collect();
            let b: Vec<_> = e.stops().iter().map(|s| (s.offset, s.depth)).collect();
            assert_eq!(a, b, "{:?}", e.text());
            let _ = e.view(7);
        }
    }
}
