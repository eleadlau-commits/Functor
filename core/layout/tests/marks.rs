use functor_core_layout::svg_marks;
use functor_defs::Defs;

#[test]
fn caret_stops_meet_mark_edges() {
    let d = Defs::std_with("", Box::new(functor_core_glyph::is_name));
    for src in ["x_i^2", "a/b", "sin(x)", "(a, b; c, d).mat", "x.hat + y", "rt_3(x + 1)", "a + b = c", "sum_(i = 1)^n i", "I_\"st\"", "x + \"if x > 0\""] {
        let atoms = d.atoms(src);
        let (_, errs, marks) = svg_marks(&d.long(src), false);
        assert!(errs.is_empty(), "{src}: {errs:?}");
        for k in src.char_indices().map(|(k, _)| k).chain([src.len()]) {
            if atoms.iter().any(|a| a.start < k && k < a.end) {
                continue;
            }
            let before = src[..k].chars().last();
            let script_on_name = atoms.iter().any(|a| a.end == k) && src[k..].starts_with(['_', '^']);
            if matches!(before, Some(',' | ';' | ' ')) || script_on_name {
                continue;
            }
            assert!(
                marks.iter().any(|m| m.span.start == k || m.span.end == k),
                "{src}: no drawn edge for the caret at {k}"
            );
        }
    }
}

#[test]
fn text_in_maths_is_a_box_with_a_caret_place_per_letter() {
    let d = Defs::std_with("", Box::new(functor_core_glyph::is_name));
    let src = "I_\"st\" + \"if x\"";
    let (_, errs, marks) = svg_marks(&d.long(src), false);
    assert!(errs.is_empty(), "{errs:?}");
    for (a, b) in [(2, 6), (9, 15)] {
        let bx = marks.iter().find(|m| m.span.start == a && m.span.end == b).expect("a mark for the whole text");
        for k in a + 1..b - 1 {
            let m = marks.iter().find(|m| m.span.start == k && m.span.end == k + 1).expect("a mark for each letter");
            assert!(m.x >= bx.x - 0.5 && m.x + m.w <= bx.x + bx.w + 0.5, "letter {k} inside its box");
        }
    }
}
