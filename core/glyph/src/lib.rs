pub use functor_glyphs::{svg, GlyphError};
use functor_prim::{print_unit, Base, Unit};

pub fn is_name(w: &str) -> bool {
    names().iter().any(|n| *n == w)
}

pub fn names() -> &'static [&'static str] {
    use std::sync::OnceLock;
    static N: OnceLock<Vec<&'static str>> = OnceLock::new();
    N.get_or_init(functor_glyphs::names)
}

pub fn is_glyph_op(name: &str) -> bool {
    functor_glyphs::is_glyph_op(name)
}

pub struct Drawn {
    pub svg: String,
    pub used: usize,
}

pub fn draw(u: &Unit, height_em: f64) -> Result<Option<Drawn>, String> {
    if !matches!(
        u.base,
        Base::Letter(_) | Base::Number(_) | Base::Name(_) | Base::Sign(_)
    ) {
        return Ok(None);
    }
    let mut head = u.clone();
    let used = u.ops.iter().take_while(|o| is_glyph_op(&o.name)).count();
    head.ops.truncate(used);
    let text = print_unit(&head);
    let names = functor_units::Names::from_list(names().iter().copied());
    let parsed = functor_units::parse(&text, &names);
    let Some(first) = parsed.row.units.first() else {
        return Ok(None);
    };
    match functor_glyphs::build(first) {
        Ok(Some(b)) => Ok(Some(Drawn {
            svg: svg(&b.glyph, height_em),
            used,
        })),
        Ok(None) => Ok(None),
        Err(e) => Err(format!("{e:?}")),
    }
}
