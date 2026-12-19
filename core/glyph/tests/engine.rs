use functor_core_glyph::{build, is_name, Built, GlyphError, ALPHABETS, DEFORMS, SIDES};
use functor_prim::{read, Options};

fn one(src: &str) -> Result<Option<Built>, GlyphError> {
    let p = read(src, &Options { vars: false, is_name: &is_name });
    assert!(p.diags.is_empty(), "{src}: {:?}", p.diags);
    build(&p.row.units[0])
}

fn ok(src: &str) -> Built {
    match one(src) {
        Ok(Some(b)) => b,
        Ok(None) => panic!("{src}: no glyph"),
        Err(e) => panic!("{src}: {}", e.message),
    }
}

fn fails(src: &str) -> String {
    match one(src) {
        Err(e) => e.message,
        _ => panic!("{src} should fail"),
    }
}

fn ink(src: &str) -> (f64, f64, f64, f64) {
    ok(src).glyph.ink_box()
}

#[test]
fn every_alphabet_draws_a_letter() {
    for a in ALPHABETS {
        let b = ok(&format!("R.alphabet({a})"));
        assert!(!b.glyph.items.is_empty(), "{a}");
        assert_eq!(b.used, 1);
    }
}

#[test]
fn alphabets_change_the_glyph() {
    let plain = ok("R").glyph.items.clone();
    for a in ["up", "bold", "frak", "script", "cal", "bb", "sans", "mono"] {
        assert_ne!(ok(&format!("R.alphabet({a})")).glyph.items, plain, "{a}");
    }
}

#[test]
fn every_deform_draws_ink() {
    let inputs = [
        ("scale", "2"),
        ("wide", "2"),
        ("tall", "2"),
        ("flip", "x"),
        ("turn", "45"),
        ("slant", "20"),
        ("bend", "30"),
        ("taper", "50"),
        ("weight", "2"),
        ("move", "30, 40"),
    ];
    assert_eq!(inputs.len(), DEFORMS.len());
    for (k, n) in inputs {
        let b = ok(&format!("to.deform({k}, {n})"));
        let (x0, y0, x1, y1) = b.glyph.ink_box();
        assert!(x1 > x0 && y1 > y0, "{k}");
    }
}

#[test]
fn flip_twice_is_the_same_shape() {
    for ax in ["x", "y"] {
        let a = ink("R");
        let b = ink(&format!("R.deform(flip, {ax}).deform(flip, {ax})"));
        for (p, q) in [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)] {
            assert!((p - q).abs() < 1e-6, "{ax}");
        }
    }
}

#[test]
fn turn_back_gives_the_same_box() {
    let a = ink("R");
    let b = ink("R.deform(turn, 37).deform(turn, -37)");
    assert!((a.2 - a.0 - (b.2 - b.0)).abs() < 1.0);
    assert!((a.3 - a.1 - (b.3 - b.1)).abs() < 1.0);
}

#[test]
fn diagonal_stretch_is_built_from_parts() {
    let b = ok("x.deform(turn, 45).deform(wide, 1.5).deform(turn, -45)");
    assert_eq!(b.used, 3);
    let (x0, _, x1, _) = b.glyph.ink_box();
    let (a0, _, a1, _) = ink("x");
    assert!(x1 - x0 > a1 - a0);
}

#[test]
fn wide_and_tall_grow_one_side() {
    let (a0, b0, a1, b1) = ink("to");
    let (c0, d0, c1, d1) = ink("to.deform(wide, 3)");
    assert!(c1 - c0 > 2.5 * (a1 - a0));
    assert!(((d1 - d0) - (b1 - b0)).abs() < 1.0);
    let (_, e0, _, e1) = ink("integral.deform(tall, 2)");
    let (_, f0, _, f1) = ink("integral");
    assert!(e1 - e0 > 1.8 * (f1 - f0));
}

#[test]
fn join_takes_many_units() {
    let one = ink("integral");
    let three = ink("integral.join(integral, integral)");
    assert!(three.2 - three.0 > 2.0 * (one.2 - one.0));
    assert_eq!(ok("a.join(e)").glyph.items.len(), 2);
    assert_eq!(ok("().join(a, e)").glyph.items.len(), 2);
}

#[test]
fn clip_removes_a_side() {
    for s in SIDES {
        let a = ink("square");
        let b = ink(&format!("square.clip({s}, 50)"));
        let (wa, ha) = (a.2 - a.0, a.3 - a.1);
        let (wb, hb) = (b.2 - b.0, b.3 - b.1);
        if *s == "left" || *s == "right" {
            assert!(wb < 0.6 * wa && (hb - ha).abs() < 1.0, "{s}");
        } else {
            assert!(hb < 0.6 * ha && (wb - wa).abs() < 1.0, "{s}");
        }
    }
    let top = ink("square.clip(top, 50)");
    let bottom = ink("square.clip(bottom, 50)");
    assert!(top.3 < bottom.3);
}

#[test]
fn fill_drops_inner_contours() {
    let g = ok("square.fill").glyph;
    let p = match &g.items[0].shape {
        functor_symbols::glyph::Shape::Outline(p) => p.to_string(),
        _ => panic!(),
    };
    assert_eq!(p.matches('M').count(), 1);
    assert!(fails("x.fill").contains("no closed area"));
}

#[test]
fn symbols_follow_the_fallback_rule() {
    let plain = ok("to").glyph;
    assert!(ok("to.alphabet(bold)").glyph.items[0].bold);
    assert_ne!(ok("to.alphabet(italic)").glyph.items, plain.items);
    assert_eq!(ok("to.alphabet(up)").glyph.items, plain.items);
    for a in ["frak", "script", "cal", "bb", "sans", "mono"] {
        assert!(
            fails(&format!("to.alphabet({a})")).contains("There is no"),
            "{a}"
        );
    }
}

#[test]
fn bad_values_give_clear_errors() {
    assert!(fails("x.deform(q, 2)").contains("not a deform kind"));
    assert!(fails("x.alphabet(q)").contains("not an alphabet"));
    assert!(fails("x.clip(up, 2)").contains("not a side"));
    assert!(fails("x.deform(scale)").contains("needs a number"));
    assert!(fails("x.alphabet(cal)").contains("no cal form of x"));
    assert!(fails("x.deform(flip, z)").contains("`x` or `y`"));
}

#[test]
fn only_leading_glyph_ops_are_used() {
    let b = ok("x.alphabet(bold).attach(top, hat).deform(scale, 2)");
    assert_eq!(b.used, 1);
    assert!(one("(a + b).deform(scale, 2)").unwrap().is_none());
}

#[test]
fn the_cache_makes_repeats_fast() {
    let src = "integral.deform(tall, 3).deform(bend, 20)";
    let t = std::time::Instant::now();
    ok(src);
    let first = t.elapsed();
    let t = std::time::Instant::now();
    for _ in 0..1000 {
        ok(src);
    }
    let again = t.elapsed() / 1000;
    assert!(again < first, "{again:?} vs {first:?}");
}

#[test]
fn move_shifts_the_ink_and_keeps_the_box() {
    let a = ok("hat").glyph;
    let b = ok("hat.deform(move, 30, -20)").glyph;
    let (p, q) = (a.ink_box(), b.ink_box());
    assert!((q.0 - p.0 - 30.0).abs() < 1e-6 && (q.1 - p.1 + 20.0).abs() < 1e-6);
    assert_eq!((a.w, a.h, a.d), (b.w, b.h, b.d));
    assert!(fails("hat.deform(move)").contains("one or two numbers"));
}
