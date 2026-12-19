mod build;

pub use build::{build, family, symbol, value_family, Built, GlyphError, ALPHABETS, AXES, DEFORMS, SIDES};
pub use functor_symbols::glyph::{Affine, Glyph};
use functor_prim::{Base, Unit};

pub fn is_name(w: &str) -> bool {
    names().iter().any(|n| *n == w)
}

pub fn names() -> &'static [&'static str] {
    use std::sync::OnceLock;
    static N: OnceLock<Vec<&'static str>> = OnceLock::new();
    N.get_or_init(build::names)
}

pub fn is_glyph_op(name: &str) -> bool {
    build::is_glyph_op(name)
}

pub fn svg(g: &Glyph, height_em: f64) -> String {
    build::svg(g, height_em)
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
    match build::build(u) {
        Ok(Some(b)) => Ok(Some(Drawn {
            svg: svg(&b.glyph, height_em),
            used: b.used,
        })),
        Ok(None) => Ok(None),
        Err(e) => Err(e.message),
    }
}
