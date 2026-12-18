use functor_core_glyph::*;
use functor_prim::{read, Options};

fn unit(src: &str) -> functor_prim::Unit {
    let r = read(
        src,
        &Options {
            vars: false,
            is_name: &is_name,
        },
    );
    assert!(r.diags.is_empty(), "{src}: {:?}", r.diags);
    r.row.units[0].clone()
}

#[test]
fn glyph_primitives_draw_on_primitive_units() {
    for s in [
        "x",
        "x.alphabet(bold)",
        "R.alphabet(bb)",
        "g.alphabet(frak)",
        "sum",
        "lparen.deform(tall,2)",
        "x.deform(turn,45).alphabet(bold)",
        "a.join(b)",
        "x.clip(right,30)",
    ] {
        let d = draw(&unit(s), 1.0).unwrap_or_else(|e| panic!("{s}: {e}"));
        let d = d.unwrap_or_else(|| panic!("{s}: no glyph"));
        assert!(d.svg.contains("<path"), "{s}");
    }
}

#[test]
fn only_glyph_operations_at_the_start_are_drawn() {
    let d = draw(&unit("x.alphabet(bold).attach(top,hat)"), 1.0)
        .unwrap()
        .unwrap();
    assert_eq!(d.used, 1);
}

#[test]
fn bad_values_give_errors() {
    assert!(draw(&unit("x.alphabet(q)"), 1.0).is_err());
}

#[test]
fn pairs_and_text_have_no_single_glyph() {
    assert!(draw(&unit("(a b)"), 1.0).unwrap().is_none());
}
