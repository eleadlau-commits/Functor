use functor_core_edit::{Editor, Key};
use functor_defs::Defs;

fn ed() -> Editor {
    Editor::new(Defs::std())
}

fn at(e: &Editor) -> String {
    format!("{}|{}", &e.text[..e.caret], &e.text[e.caret..])
}

#[test]
fn slash_6_3() {
    let mut e = ed();
    e.type_str("a/b ");
    assert_eq!(at(&e), "((a)/(b)) |");
    assert!(e.defs().errors(&e.text).is_empty());
    let mut e = ed();
    e.type_str("a/(");
    assert_eq!(at(&e), "a/(|())");
}

#[test]
fn script_6_3() {
    let mut e = ed();
    e.type_str("x^2 ");
    assert_eq!(e.text, "(x)^(2) ");
    let mut e = ed();
    e.type_str("lim_n ");
    assert_eq!(e.text, "lim_(n) ");
}

#[test]
fn bracket_6_3() {
    let mut e = ed();
    e.type_str("(");
    assert_eq!(at(&e), "(|()).p");
    e.type_str("a + b");
    assert_eq!(e.text, "(a + b).p");
    assert!(e.defs().errors(&e.text).is_empty());
}

#[test]
fn function_waits_for_space_or_bracket() {
    let mut e = ed();
    e.type_str("sin");
    assert_eq!(at(&e), "sin|");
    e.type_str(" ");
    assert_eq!(at(&e), "sin(|())");
    e.type_str("x");
    assert_eq!(e.text, "sin(x)");
    let mut e = ed();
    e.type_str("sin ");
    e.key(Key::Undo);
    assert_eq!(at(&e), "sin|");
    e.type_str("h");
    assert_eq!(e.text, "sinh");
    let mut e = ed();
    e.type_str("sin^2");
    e.key(Key::Right);
    e.type_str(" x");
    assert_eq!(e.text, "sin^(2)(x)");
    let mut e = ed();
    e.type_str("f x");
    assert_eq!(e.text, "f(x)");
    let mut e = ed();
    e.type_str("lim x");
    assert_eq!(e.text, "lim x");
    let mut e = ed();
    e.type_str("a + b");
    assert_eq!(e.text, "a + b");
}

#[test]
fn undo_takes_back_only_the_auto_change() {
    let mut e = ed();
    e.type_str("a/b ");
    e.key(Key::Undo);
    assert_eq!(at(&e), "a/b|");
    e.key(Key::Undo);
    assert_eq!(at(&e), "a/|");
}

#[test]
fn delete_last_unit_leaves_empty_6_3() {
    let mut e = ed();
    e.type_str("x^2 ");
    e.key(Key::Left);
    e.key(Key::Left);
    assert_eq!(at(&e), "(x)^(2|) ");
    e.key(Key::Backspace);
    assert_eq!(at(&e), "(x)^(|()) ");
    e.key(Key::Backspace);
    assert_eq!(e.sel.map(|s| &e.text[s.start..s.end]), Some("(())"));
}

#[test]
fn names_and_ops_are_atomic() {
    let mut e = Editor::with_text(Defs::std(), "lim x.hat");
    assert_eq!(e.stops(), vec![0, 3, 4, 5, 9]);
    e.key(Key::Backspace);
    assert_eq!(e.text, "lim x");
    e.key(Key::Home);
    e.key(Key::Delete);
    assert_eq!(e.text, " x");
}

#[test]
fn backspace_after_pair_selects_first() {
    let mut e = Editor::with_text(Defs::std(), "(a + b).p y");
    e.caret = 7;
    e.key(Key::Backspace);
    assert_eq!(e.sel.map(|s| &e.text[s.start..s.end]), Some("(a + b)"));
    e.key(Key::Backspace);
    assert_eq!(e.text, ".p y");
}

#[test]
fn hand_text_is_not_rewritten() {
    let mut e = Editor::with_text(Defs::std(), "x_i^2");
    e.key(Key::Left);
    e.key(Key::End);
    assert_eq!(e.text, "x_i^2");
}

#[test]
fn random_keys_keep_caret_on_stops() {
    let keys = [
        Key::Char('a'),
        Key::Char('x'),
        Key::Char('/'),
        Key::Char('^'),
        Key::Char('_'),
        Key::Char('('),
        Key::Char(' '),
        Key::Char('2'),
        Key::Char('s'),
        Key::Char('i'),
        Key::Char('n'),
        Key::Char(','),
        Key::Backspace,
        Key::Delete,
        Key::Left,
        Key::Right,
        Key::Home,
        Key::End,
        Key::Undo,
    ];
    let mut seed: u64 = 11;
    for round in 0..300 {
        let mut e = ed();
        for _ in 0..40 {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            e.key(keys[(seed >> 33) as usize % keys.len()]);
            assert!(e.caret <= e.text.len());
            assert!(e.text.is_char_boundary(e.caret));
            if e.sel.is_none() && !matches!(e.text.as_str(), "") {
                assert!(e.stops().contains(&e.caret), "{:?} at {}", e.text, e.caret);
            }
        }
    }
}

#[test]
fn bracket_after_function_opens_its_box() {
    let mut e = ed();
    e.type_str("f(x");
    assert_eq!(at(&e), "f(x|)");
    let mut e = ed();
    e.type_str("sin^2(x");
    assert_eq!(e.text, "sin^2(x)");
    let mut e = ed();
    e.type_str("y(x");
    assert_eq!(e.text, "y(x).p");
    let mut e = ed();
    e.type_str("f");
    assert_eq!(e.text, "f");
}

#[test]
fn close_bracket_moves_out_6_3() {
    let mut e = ed();
    e.type_str("(a)");
    assert_eq!(at(&e), "(a)|.p");
    let mut e = ed();
    e.type_str("a/()");
    assert_eq!(at(&e), "a/(())|");
    let mut e = ed();
    e.type_str("x^(2 + 1) + y");
    assert_eq!(e.text, "(x)^(2 + 1) + y");
}

fn sp() -> Editor {
    ed()
}

#[test]
fn on_space_finishes_the_unit() {
    let mut e = sp();
    e.type_str("a/b");
    assert_eq!(e.text, "a/b");
    e.type_str(" + x_i^2 ");
    assert_eq!(e.text, "((a)/(b)) + (x)_(i)^(2) ");
    e.key(Key::Undo);
    assert_eq!(at(&e), "((a)/(b)) + x_i^2|");
    let mut e = sp();
    e.type_str("sin^2 x");
    assert_eq!(e.text, "sin^(2)(x)");
    let mut e = sp();
    e.type_str("a/(b + c) ");
    assert_eq!(e.text, "((a)/(b + c)) ");
    let mut e = sp();
    e.type_str("a/b");
    e.key(Key::Home);
    assert_eq!(e.text, "a/b");
    let mut e = sp();
    e.type_str("a/b/c ");
    assert_eq!(e.text, "a/b/c ");
    assert!(!e.defs().errors(&e.text).is_empty());
}

#[test]
fn unbox_turns_a_unit_back_into_text() {
    let mut e = sp();
    e.type_str("a/b + x_i^2 ");
    e.key(Key::Unbox);
    assert_eq!(at(&e), "((a)/(b)) + x_i^2|");
    e.type_str("3 ");
    assert_eq!(e.text, "((a)/(b)) + (x)_(i)^(23) ");
    e.key(Key::Home);
    e.key(Key::Right);
    e.key(Key::Unbox);
    assert_eq!(e.text, "((a)/(b)) + (x)_(i)^(23) ");
}

#[test]
fn typing_after_drawn_brackets_goes_after_p() {
    let mut e = ed();
    e.type_str("(a+b)/c");
    assert!(!e.text.contains("c.p"), "{}", e.text);
    let mut e = ed();
    e.type_str("(a)+b");
    assert!(e.text.starts_with("(a).p"), "{}", e.text);
    let mut e = ed();
    e.type_str("(a).hat");
    assert!(e.text.starts_with("(a).p.hat") || e.text.starts_with("(a).hat"), "{}", e.text);
}

#[test]
fn shift_selects_whole_units() {
    let mut e = Editor::with_text(Defs::std(), "a + x_i^2");
    let mut seen = Vec::new();
    for _ in 0..6 {
        e.key(Key::SelLeft);
        let s = e.sel.unwrap();
        seen.push(e.text[s.start..s.end].to_string());
    }
    assert_eq!(seen[0], "2");
    assert!(seen.contains(&"x_i^2".to_string()), "{seen:?}");
    assert!(!seen.iter().any(|x| x == "i^2" || x == "_i^2" || x == "^2"), "{seen:?}");
    assert_eq!(seen[5], "a + x_i^2");
    e.key(Key::SelAll);
    assert_eq!(e.sel.map(|s| (s.start, s.end)), Some((0, e.text.len())));
    e.key(Key::Char('y'));
    assert_eq!(e.text, "y");
}
