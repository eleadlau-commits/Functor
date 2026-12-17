use std::rc::Rc;

use functor_symbols::deform::{self, Axis};
use functor_symbols::glyph::{self, font_glyph, path_points, Affine, Glyph, Item, Shape};
use functor_symbols::symbols;
use functor_units::{Base, Op, Row, Unit};

pub const ALPHABETS: &[&str] = &[
    "up", "italic", "bold", "frak", "script", "cal", "bb", "sans", "mono",
];
pub const DEFORMS: &[&str] = &[
    "scale", "wide", "tall", "flip", "turn", "slant", "bend", "taper", "weight", "move",
];
pub const SIDES: &[&str] = &["left", "right", "top", "bottom"];
pub const AXES: &[&str] = &["x", "y"];

const DRAWN: &[(u32, &str, u32)] = &[];

const EXTRA: &[(&str, u32)] = &[
    ("hat", 0x2C6),
    ("bar", 0xAF),
    ("dot", 0x2D9),
    ("ddot", 0xA8),
    ("tilde", 0x2DC),
    ("check", 0x2C7),
    ("breve", 0x2D8),
    ("ring", 0x2DA),
    ("arrow", 0x2192),
    ("harpoon", 0x21C0),
    ("circle", 0x25CB),
    ("slash", 0x2F),
    ("ne", 0x2260),
    ("radical", 0x221A),
    ("lparen", 0x28),
    ("rparen", 0x29),
    ("lbracket", 0x5B),
    ("rbracket", 0x5D),
    ("lbrace", 0x7B),
    ("rbrace", 0x7D),
    ("langle", 0x27E8),
    ("rangle", 0x27E9),
    ("vbar", 0x7C),
    ("dvbar", 0x2016),
    ("lfloor", 0x230A),
    ("rfloor", 0x230B),
    ("lceil", 0x2308),
    ("rceil", 0x2309),
];

pub fn names() -> Vec<&'static str> {
    let mut v = symbols::all_names();
    v.extend(EXTRA.iter().map(|(n, _)| *n));
    v.push("rule");
    v
}

pub fn symbol(name: &str) -> Option<Glyph> {
    font(named_cp(name)?)
}

pub fn is_glyph_op(name: &str) -> bool {
    matches!(name, "alphabet" | "deform" | "join" | "clip" | "fill")
}

pub fn value_family(op: &str, i: usize) -> Option<&'static str> {
    match (op, i) {
        ("alphabet", 0) => Some("alphabet"),
        ("deform", 0) => Some("deform"),
        ("clip", 0) => Some("side"),
        _ => None,
    }
}

pub fn family(name: &str) -> &'static [&'static str] {
    match name {
        "alphabet" => ALPHABETS,
        "deform" => DEFORMS,
        "side" => SIDES,
        "axis" => AXES,
        _ => &[],
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlyphError {
    pub op: usize,
    pub message: String,
}

pub struct Built {
    pub glyph: Rc<Glyph>,
    pub used: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Src {
    Latin(char),
    Digit(char),
    Greek(usize, bool),
    Symbol(u32),
}

#[derive(Clone, Copy)]
struct Style {
    fam: &'static str,
    bold: bool,
    italic: Option<bool>,
}

fn err(op: usize, message: impl Into<String>) -> GlyphError {
    GlyphError {
        op,
        message: message.into(),
    }
}

fn sources(base: &Base) -> Option<(Vec<Src>, bool)> {
    match base {
        Base::Letter(c) => Some((vec![Src::Latin(*c)], true)),
        Base::Number(n) => Some((
            n.chars()
                .map(|c| {
                    if c.is_ascii_digit() {
                        Src::Digit(c)
                    } else {
                        Src::Symbol(c as u32)
                    }
                })
                .collect(),
            false,
        )),
        Base::Sign(c) => Some((
            vec![Src::Symbol(match c {
                '-' => 0x2212,
                '*' => 0x2217,
                c => *c as u32,
            })],
            false,
        )),
        Base::Name(n) => {
            let lower = n.to_lowercase();
            if let Some(i) = symbols::greek_index(&lower) {
                let upper = n.starts_with(|c: char| c.is_ascii_uppercase());
                return Some((vec![Src::Greek(i, upper)], !upper));
            }
            if let Some(s) = named_cp(n) {
                return Some((vec![Src::Symbol(s)], false));
            }
            if n.chars().all(|c| c.is_ascii_alphabetic()) {
                return Some((n.chars().map(Src::Latin).collect(), false));
            }
            None
        }
        Base::Nil => Some((Vec::new(), false)),
        _ => None,
    }
}

fn named_cp(n: &str) -> Option<u32> {
    let alias = match n {
        "eq" => "=",
        "lt" => "<",
        "gt" => ">",
        "plus" => "+",
        "minus" => "-",
        _ => n,
    };
    match alias {
        "=" => return Some('=' as u32),
        "<" => return Some('<' as u32),
        ">" => return Some('>' as u32),
        "+" => return Some('+' as u32),
        "-" => return Some(0x2212),
        _ => {}
    }
    if let Some((_, cp)) = EXTRA.iter().find(|(name, _)| *name == alias) {
        return Some(*cp);
    }
    symbols::named(alias).map(|s| s.cp)
}

fn latin(c: char, base_lower: u32, base_upper: u32) -> Option<u32> {
    match c {
        'a'..='z' => Some(base_lower + (c as u32 - 'a' as u32)),
        'A'..='Z' => Some(base_upper + (c as u32 - 'A' as u32)),
        _ => None,
    }
}

fn greek_cp(i: usize, upper: bool, base_lower: u32, base_upper: u32) -> u32 {
    if upper {
        base_upper + i as u32
    } else {
        base_lower + i as u32
    }
}

enum Pick {
    Cp(u32),
    Bold(u32),
    Slant(u32),
    BoldSlant(u32),
    None,
}

fn pick(src: Src, st: Style, default_italic: bool) -> Pick {
    let it = st.italic.unwrap_or(default_italic && st.fam == "serif");
    let b = st.bold;
    match src {
        Src::Latin(c) => {
            let cp = match (st.fam, b, it) {
                ("serif", false, false) => Some(c as u32),
                ("serif", false, true) => symbols::italic_letter(c),
                ("serif", true, false) => latin(c, 0x1D41A, 0x1D400),
                ("serif", true, true) => latin(c, 0x1D482, 0x1D468),
                ("sans", false, false) => latin(c, 0x1D5BA, 0x1D5A0),
                ("sans", true, false) => latin(c, 0x1D5EE, 0x1D5D4),
                ("sans", false, true) => latin(c, 0x1D622, 0x1D608),
                ("sans", true, true) => latin(c, 0x1D656, 0x1D63C),
                ("frak", true, _) => latin(c, 0x1D586, 0x1D56C),
                ("frak", false, _) => symbols::fraktur_letter(c),
                ("script", true, _) => latin(c, 0x1D4EA, 0x1D4D0),
                ("script", false, _) => symbols::script_letter(c),
                ("bb", _, _) => symbols::double_struck(c),
                ("mono", _, _) => latin(c, 0x1D68A, 0x1D670),
                ("cal", _, _) => c
                    .is_ascii_uppercase()
                    .then_some(symbols::CAL_BASE + c as u32),
                _ => None,
            };
            let Some(cp) = cp else { return Pick::None };
            let has_bold = st.fam != "bb" && st.fam != "mono" && st.fam != "cal";
            let has_italic = st.fam == "serif" || st.fam == "sans";
            let slant = it && !has_italic && st.italic == Some(true);
            match (b && !has_bold, slant) {
                (true, true) => Pick::BoldSlant(cp),
                (true, false) => Pick::Bold(cp),
                (false, true) => Pick::Slant(cp),
                _ => Pick::Cp(cp),
            }
        }
        Src::Digit(c) => {
            let d = c as u32 - '0' as u32;
            let cp = match (st.fam, b) {
                ("serif", false) => Some(c as u32),
                ("serif", true) => Some(0x1D7CE + d),
                ("bb", _) => Some(0x1D7D8 + d),
                ("sans", false) => Some(0x1D7E2 + d),
                ("sans", true) => Some(0x1D7EC + d),
                ("mono", _) => Some(0x1D7F6 + d),
                _ => None,
            };
            let Some(cp) = cp else { return Pick::None };
            let bold_fb = b && matches!(st.fam, "bb" | "mono");
            match (bold_fb, it) {
                (true, true) => Pick::BoldSlant(cp),
                (true, false) => Pick::Bold(cp),
                (false, true) => Pick::Slant(cp),
                _ => Pick::Cp(cp),
            }
        }
        Src::Greek(i, upper) => {
            let cp = match (st.fam, b, it) {
                ("serif", false, false) => {
                    if upper {
                        0x391 + i as u32
                    } else {
                        0x3B1 + i as u32
                    }
                }
                ("serif", false, true) => greek_cp(i, upper, 0x1D6FC, 0x1D6E2),
                ("serif", true, false) => greek_cp(i, upper, 0x1D6C2, 0x1D6A8),
                ("serif", true, true) => greek_cp(i, upper, 0x1D736, 0x1D71C),
                ("sans", true, false) => greek_cp(i, upper, 0x1D770, 0x1D756),
                ("sans", true, true) => greek_cp(i, upper, 0x1D7AA, 0x1D790),
                _ => return Pick::None,
            };
            Pick::Cp(cp)
        }
        Src::Symbol(cp) => {
            if let Some((_, _, drawn)) = DRAWN.iter().find(|(c, f, _)| *c == cp && *f == st.fam) {
                return Pick::Cp(*drawn);
            }
            if st.fam != "serif" {
                return Pick::None;
            }
            match (b, st.italic == Some(true)) {
                (true, true) => Pick::BoldSlant(cp),
                (true, false) => Pick::Bold(cp),
                (false, true) => Pick::Slant(cp),
                _ => Pick::Cp(cp),
            }
        }
    }
}

const SLANT: f64 = 12.0;

fn font(cp: u32) -> Option<Glyph> {
    font_glyph(cp, false)?;
    Glyph::from_font(cp, false)
}

fn letter_glyph(src: Src, st: Style, default_italic: bool) -> Result<Glyph, String> {
    let shown = |src: Src| match src {
        Src::Latin(c) | Src::Digit(c) => c.to_string(),
        Src::Greek(i, up) => {
            let n = symbols::GREEK[i];
            if up {
                let mut s = n.to_string();
                s[..1].make_ascii_uppercase();
                s
            } else {
                n.to_string()
            }
        }
        Src::Symbol(cp) => char::from_u32(cp).map(String::from).unwrap_or_default(),
    };
    let missing = || {
        format!(
            "There is no {} form of {}.",
            st.fam.replace("serif", "plain"),
            shown(src)
        )
    };
    let (cp, bold, slant) = match pick(src, st, default_italic) {
        Pick::Cp(c) => (c, false, false),
        Pick::Bold(c) => (c, true, false),
        Pick::Slant(c) => (c, false, true),
        Pick::BoldSlant(c) => (c, true, true),
        Pick::None => return Err(missing()),
    };
    let mut g = font(cp).ok_or_else(missing)?;
    if bold {
        g = g.emboldened();
    }
    if slant {
        g = deform::slant(&g, SLANT);
    }
    Ok(g)
}

fn side_by_side(parts: Vec<Glyph>) -> Glyph {
    let mut out = Glyph::empty(0.0);
    for p in parts {
        let dx = out.w;
        out.items.extend(p.transformed(Affine::translate(dx, 0.0)));
        out.w += p.w;
        out.h = out.h.max(p.h);
        out.d = out.d.max(p.d);
    }
    out
}

fn word(r: &Row) -> Option<String> {
    if r.units.len() != 1 || !r.units[0].chain.is_empty() || r.units[0].has_slots() {
        return None;
    }
    match &r.units[0].base {
        Base::Word(w) | Base::Name(w) => Some(w.clone()),
        Base::Letter(c) => Some(c.to_string()),
        _ => None,
    }
}

fn number(r: &Row) -> Option<f64> {
    match r.units.as_slice() {
        [u] => match &u.base {
            Base::Number(n) if u.chain.is_empty() && !u.has_slots() => n.parse().ok(),
            _ => None,
        },
        [s, u] => match (&s.base, &u.base) {
            (Base::Sign('-'), Base::Number(n)) if u.chain.is_empty() && !u.has_slots() => {
                n.parse::<f64>().ok().map(|v| -v)
            }
            _ => None,
        },
        _ => None,
    }
}

fn args(op: &Op) -> &[Row] {
    op.args.as_deref().unwrap_or(&[])
}

fn about_centre(g: &Glyph, m: [f64; 4]) -> Glyph {
    let (x0, y0, x1, y1) = g.ink_box();
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let tf = Affine::translate(-cx, -cy)
        .then(Affine([m[0], m[1], m[2], m[3], 0.0, 0.0]))
        .then(Affine::translate(cx, cy));
    let mut out = Glyph {
        items: g.transformed(tf),
        ..g.clone()
    };
    let (nx0, ny0, nx1, ny1) = out.ink_box();
    let shift = x0 - nx0;
    out.items = out
        .items
        .iter()
        .map(|it| Item {
            tf: it.tf.then(Affine::translate(shift, 0.0)),
            ..it.clone()
        })
        .collect();
    out.w = (g.w + (nx1 - nx0) - (x1 - x0)).max(0.0);
    out.h = g.h.max(ny1);
    out.d = g.d.max(-ny0);
    out
}

fn stretch(g: &Glyph, axis: Axis, k: f64) -> Glyph {
    if k > 1.0 {
        let (x0, y0, x1, y1) = g.ink_box();
        let size = if axis == Axis::X { x1 - x0 } else { y1 - y0 };
        return deform::deform(g, axis, size * (k - 1.0));
    }
    let m = if axis == Axis::X {
        [k, 0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0, k]
    };
    about_centre(g, m)
}

fn apply_deform(g: &Glyph, op: &Op, i: usize) -> Result<Glyph, GlyphError> {
    let a = args(op);
    let kind = a.first().and_then(word).ok_or_else(|| {
        err(
            i,
            "`.deform` needs a kind first, such as `.deform(scale, 2)`.",
        )
    })?;
    if !DEFORMS.contains(&kind.as_str()) {
        return Err(err(
            i,
            format!(
                "`{kind}` is not a deform kind. Use one of: {}.",
                DEFORMS.join(", ")
            ),
        ));
    }
    let n = |dflt: Option<f64>| -> Result<f64, GlyphError> {
        match a.get(1) {
            Some(r) => number(r).ok_or_else(|| {
                err(
                    i,
                    format!("`.deform({kind}, …)` needs a number as its second input."),
                )
            }),
            None => dflt.ok_or_else(|| {
                err(
                    i,
                    format!("`.deform({kind}, …)` needs a number, such as `.deform({kind}, 2)`."),
                )
            }),
        }
    };
    if kind == "move" {
        let dx = a.get(1).and_then(number);
        let dy = match a.get(2) {
            Some(r) => number(r),
            None => Some(0.0),
        };
        let (Some(dx), Some(dy), true) = (dx, dy, a.len() <= 3) else {
            return Err(err(
                i,
                "`.deform(move, x, y)` needs one or two numbers, in thousandths of an em.",
            ));
        };
        if dx.abs() > 5000.0 || dy.abs() > 5000.0 {
            return Err(err(i, "A move must be at most 5000 each way."));
        }
        return Ok(Glyph {
            items: g.transformed(Affine::translate(dx, dy)),
            ..g.clone()
        });
    }
    if a.len() > 2 {
        return Err(err(i, "`.deform` takes at most two inputs."));
    }
    let out = match kind.as_str() {
        "scale" => {
            let s = n(None)?;
            if s <= 0.0 || s > 20.0 {
                return Err(err(i, "The scale must be more than 0 and at most 20."));
            }
            g.magnified(s)
        }
        "wide" | "tall" => {
            let k = n(None)?;
            if k <= 0.0 || k > 20.0 {
                return Err(err(i, "The factor must be more than 0 and at most 20."));
            }
            stretch(g, if kind == "wide" { Axis::X } else { Axis::Y }, k)
        }
        "flip" => {
            let ax = match a.get(1) {
                None => "x".to_string(),
                Some(r) => word(r).unwrap_or_default(),
            };
            match ax.as_str() {
                "x" => g.reflect("flip"),
                "y" => g.reflect("flipv"),
                _ => return Err(err(i, "`.deform(flip, …)` takes `x` or `y`.")),
            }
        }
        "turn" => {
            let deg = n(None)?;
            let t = (-deg).to_radians();
            let (s, c) = t.sin_cos();
            let fix = |v: f64| if v.abs() < 1e-12 { 0.0 } else { v };
            about_centre(g, [fix(c), fix(-s), fix(s), fix(c)])
        }
        "slant" => {
            let deg = n(Some(SLANT))?;
            if deg.abs() >= 80.0 {
                return Err(err(i, "The slant must be less than 80 degrees."));
            }
            deform::slant(g, deg)
        }
        "bend" => {
            let deg = n(None)?;
            if deg.abs() > 180.0 {
                return Err(err(i, "The bend must be at most 180 degrees."));
            }
            deform::bend(g, deg)
        }
        "taper" => {
            let p = n(None)?;
            if !(5.0..=100.0).contains(&p) {
                return Err(err(i, "The taper must be from 5 to 100 percent."));
            }
            deform::taper(g, p)
        }
        "weight" => {
            let times = n(Some(1.0))?;
            if !(1.0..=4.0).contains(&times) || times.fract() != 0.0 {
                return Err(err(i, "The weight must be 1, 2, 3 or 4."));
            }
            let mut out = g.clone();
            for _ in 0..times as usize {
                out = out.emboldened();
            }
            out
        }
        _ => unreachable!(),
    };
    Ok(out)
}

fn turned(g: &Glyph, quarter: bool) -> Glyph {
    let tf = if quarter {
        Affine([0.0, 1.0, -1.0, 0.0, 0.0, 0.0])
    } else {
        Affine([0.0, -1.0, 1.0, 0.0, 0.0, 0.0])
    };
    Glyph {
        items: g.transformed(tf),
        ..g.clone()
    }
}

fn apply_clip(g: &Glyph, op: &Op, i: usize) -> Result<Glyph, GlyphError> {
    let a = args(op);
    let side = a.first().and_then(word).ok_or_else(|| {
        err(
            i,
            "`.clip` needs a side first, such as `.clip(bottom, 50)`.",
        )
    })?;
    if !SIDES.contains(&side.as_str()) {
        return Err(err(
            i,
            format!("`{side}` is not a side. Use one of: {}.", SIDES.join(", ")),
        ));
    }
    let p = match a.get(1) {
        Some(r) => number(r).ok_or_else(|| err(i, "The second input of `.clip` is a percent."))?,
        None => 50.0,
    };
    if !(0.0..=100.0).contains(&p) {
        return Err(err(i, "The clip must be from 0 to 100 percent."));
    }
    if a.len() > 2 {
        return Err(err(i, "`.clip` takes at most two inputs."));
    }
    let vertical = side == "top" || side == "bottom";
    let work = if vertical { turned(g, true) } else { g.clone() };
    let (x0, _, x1, _) = work.ink_box();
    let cut_w = (x1 - x0) * p / 100.0;
    let left_side = matches!(side.as_str(), "left" | "top");
    let gap = if left_side {
        (f64::NEG_INFINITY, x0 + cut_w)
    } else {
        (x1 - cut_w, f64::INFINITY)
    };
    let cut = deform::cut(&work, &[gap]);
    let back = if vertical { turned(&cut, false) } else { cut };
    Ok(Glyph {
        w: g.w,
        h: g.h,
        d: g.d,
        items: back.items,
        italic: g.italic,
    })
}

fn contours(p: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    for (k, ch) in p.char_indices() {
        if (ch == 'M' || ch == 'm') && k > start {
            out.push(&p[start..k]);
            start = k;
        }
    }
    if start < p.len() {
        out.push(&p[start..]);
    }
    out
}

fn bbox(c: &str) -> (f64, f64, f64, f64) {
    let mut b = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for (x, y) in path_points(c) {
        b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
    }
    b
}

fn inside(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> bool {
    a.0 >= b.0 && a.1 >= b.1 && a.2 <= b.2 && a.3 <= b.3 && a != b
}

fn apply_fill(g: &Glyph, op: &Op, i: usize) -> Result<Glyph, GlyphError> {
    if op.args.is_some() {
        return Err(err(i, "`.fill` takes no input."));
    }
    let mut changed = false;
    let items = g
        .items
        .iter()
        .map(|it| {
            let p: &str = match &it.shape {
                Shape::Font(p) => p,
                Shape::Outline(p) => p,
                Shape::Stroke(_) => return it.clone(),
            };
            let cs = contours(p);
            let boxes: Vec<_> = cs.iter().map(|c| bbox(c)).collect();
            let keep: String = cs
                .iter()
                .zip(&boxes)
                .filter(|(_, b)| !boxes.iter().any(|o| inside(**b, *o)))
                .map(|(c, _)| *c)
                .collect();
            if keep.len() == p.len() {
                return it.clone();
            }
            changed = true;
            Item {
                shape: Shape::Outline(Rc::from(keep)),
                ..it.clone()
            }
        })
        .collect();
    if !changed {
        return Err(err(i, "This glyph has no closed area to fill."));
    }
    Ok(Glyph { items, ..g.clone() })
}

fn apply_join(g: &Glyph, op: &Op, i: usize) -> Result<Glyph, GlyphError> {
    let a = args(op);
    if a.is_empty() {
        return Err(err(
            i,
            "`.join` needs at least one unit, such as `a.join(e)`.",
        ));
    }
    let mut out = g.clone();
    for r in a {
        let [u] = r.units.as_slice() else {
            return Err(err(i, "Each input of `.join` is one unit."));
        };
        let built = build(u).map_err(|e| err(i, e.message))?;
        let Some(b) = built else {
            return Err(err(i, "This unit has no glyph to join."));
        };
        if b.used < u.chain.len() || u.has_slots() {
            return Err(err(
                i,
                "A unit inside `.join` can use only glyph operations.",
            ));
        }
        out = if out.items.is_empty() {
            (*b.glyph).clone()
        } else {
            out.join(&b.glyph)
        };
    }
    Ok(out)
}

fn recipe(u: &Unit, used: usize) -> String {
    let mut p = Unit {
        chain: u.chain[..used].to_vec(),
        sub: None,
        sup: None,
        ..u.clone()
    };
    p.glued = false;
    let row = Row {
        units: vec![p],
        span: Default::default(),
    };
    format!(
        "next1:{}",
        functor_units::print(&functor_units::plain(&row))
    )
}

pub fn build(u: &Unit) -> Result<Option<Built>, GlyphError> {
    let Some((srcs, default_italic)) = sources(&u.base) else {
        return Ok(None);
    };
    let used = u.chain.iter().take_while(|o| is_glyph_op(&o.name)).count();
    let key = recipe(u, used);
    let mut failure = None;
    let g = glyph::cached(&key, || match build_chain(u, &srcs, default_italic, used) {
        Ok(g) => Some(g),
        Err(e) => {
            failure = Some(e);
            None
        }
    });
    match (g, failure) {
        (Some(glyph), _) => Ok(Some(Built { glyph, used })),
        (None, Some(e)) => Err(e),
        (None, None) => Ok(None),
    }
}

fn build_chain(
    u: &Unit,
    srcs: &[Src],
    default_italic: bool,
    used: usize,
) -> Result<Glyph, GlyphError> {
    let mut st = Style {
        fam: "serif",
        bold: false,
        italic: None,
    };
    let mut k = 0;
    while k < used && u.chain[k].name == "alphabet" {
        set_style(&mut st, &u.chain[k], k)?;
        k += 1;
    }
    let first_alpha = u
        .chain
        .iter()
        .position(|o| o.name == "alphabet")
        .unwrap_or(0);
    let parts = srcs
        .iter()
        .map(|s| letter_glyph(*s, st, default_italic))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|m| err(if k > 0 { k - 1 } else { first_alpha }, m))?;
    let mut g = side_by_side(parts);
    g.italic = default_italic && st.italic != Some(false) && st.fam == "serif";
    for (i, op) in u.chain.iter().enumerate().take(used).skip(k) {
        g = match op.name.as_str() {
            "alphabet" => {
                let mut s2 = Style {
                    fam: "serif",
                    bold: false,
                    italic: None,
                };
                set_style(&mut s2, op, i)?;
                if s2.fam != "serif" {
                    return Err(err(
                        i,
                        format!(
                            "There is no {} form after a deform. Put `.alphabet` first.",
                            s2.fam
                        ),
                    ));
                }
                let mut out = g;
                if s2.bold {
                    out = out.emboldened();
                }
                if s2.italic == Some(true) {
                    out = deform::slant(&out, SLANT);
                }
                out
            }
            "deform" => apply_deform(&g, op, i)?,
            "clip" => apply_clip(&g, op, i)?,
            "fill" => apply_fill(&g, op, i)?,
            "join" => apply_join(&g, op, i)?,
            _ => g,
        };
    }
    Ok(g)
}

fn set_style(st: &mut Style, op: &Op, i: usize) -> Result<(), GlyphError> {
    let a = args(op);
    let [r] = a else {
        return Err(err(
            i,
            "`.alphabet` takes one input, such as `.alphabet(frak)`.",
        ));
    };
    let v = word(r).unwrap_or_default();
    match v.as_str() {
        "up" => st.italic = Some(false),
        "italic" => st.italic = Some(true),
        "bold" => st.bold = true,
        "frak" | "script" | "cal" | "bb" | "sans" | "mono" => {
            st.fam = ALPHABETS
                .iter()
                .find(|x| **x == v)
                .copied()
                .unwrap_or("serif")
        }
        _ => {
            return Err(err(
                i,
                format!(
                    "`{v}` is not an alphabet. Use one of: {}.",
                    ALPHABETS.join(", ")
                ),
            ))
        }
    }
    Ok(())
}

pub fn svg(g: &Glyph, height_em: f64) -> String {
    g.to_svg(height_em)
}
