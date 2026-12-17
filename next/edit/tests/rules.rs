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
    assert_eq!(e.text(), "x_1");
    e.key("Undo");
    assert_eq!(e.text(), "x_");
    e.key("Redo");
    assert_eq!(e.text(), "x_1");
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
    e.key("Backspace");
    assert_eq!(e.text(), "x_");
    e.key("Backspace");
    assert_eq!(e.text(), "x");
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
        let mut e = Editor::new("");
        let mut start = String::new();
        for _ in 0..(next() % 6) {
            start.push_str(pool[(next() % 25) as usize]);
        }
        e.set_text(&start);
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
        for _ in 0..edits {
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
