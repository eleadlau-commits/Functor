use std::rc::Rc;

use functor_core_glyph::{build, Affine, Glyph};
use functor_prim::{args, cells, Base, Op, Row, Span, Unit};
use functor_symbols::deform::{self, Axis};

pub const AXIS: f64 = 250.0;
const RULE: f64 = 40.0;
const MU: f64 = 1000.0 / 18.0;

#[derive(Clone)]
enum Draw {
    G(Rc<Glyph>),
    Rule(f64, f64),
    Line(f64, f64, f64, f64),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub span: Span,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub d: f64,
}

#[derive(Clone, Default)]
pub struct LBox {
    pub w: f64,
    pub h: f64,
    pub d: f64,
    items: Vec<(Affine, Draw)>,
    pub marks: Vec<Mark>,
}

impl LBox {
    fn glyph(g: Rc<Glyph>, s: f64) -> LBox {
        LBox {
            w: g.w * s,
            h: g.h * s,
            d: g.d * s,
            items: vec![(Affine::scale(s, s), Draw::G(g))],
            marks: Vec::new(),
        }
    }

    fn place(&mut self, other: LBox, x: f64, y: f64) {
        let t = Affine::translate(x, y);
        for (a, d) in other.items {
            self.items.push((a.then(t), d));
        }
        for m in other.marks {
            self.marks.push(Mark {
                x: m.x + x,
                y: m.y + y,
                ..m
            });
        }
    }

    fn rule(&mut self, x: f64, y: f64, w: f64, h: f64) {
        self.items
            .push((Affine::translate(x, y), Draw::Rule(w, h)));
    }

    fn scaled_about_axis(self, k: f64) -> LBox {
        let t = Affine::translate(0.0, -AXIS)
            .then(Affine::scale(k, k))
            .then(Affine::translate(0.0, AXIS));
        LBox {
            w: self.w * k,
            h: (self.h - AXIS) * k + AXIS,
            d: (self.d + AXIS) * k - AXIS,
            items: self.items.into_iter().map(|(a, d)| (a.then(t), d)).collect(),
            marks: self
                .marks
                .into_iter()
                .map(|m| Mark {
                    x: m.x * k,
                    y: (m.y - AXIS) * k + AXIS,
                    w: m.w * k,
                    h: m.h * k,
                    d: m.d * k,
                    ..m
                })
                .collect(),
        }
    }

    pub fn ink(&self) -> (f64, f64, f64, f64) {
        let mut e = (
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        );
        for (a, d) in &self.items {
            let b = match d {
                Draw::G(g) => {
                    if g.items.is_empty() {
                        continue;
                    }
                    ink(g)
                }
                Draw::Rule(w, h) => (0.0, 0.0, *w, *h),
                Draw::Line(x0, y0, x1, y1) => (x0.min(*x1), y0.min(*y1), x0.max(*x1), y0.max(*y1)),
            };
            for (x, y) in [(b.0, b.1), (b.2, b.1), (b.0, b.3), (b.2, b.3)] {
                let (x, y) = a.apply(x, y);
                e = (e.0.min(x), e.1.min(y), e.2.max(x), e.3.max(y));
            }
        }
        e
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Class {
    Ord,
    Func,
    Large,
    Bin,
    Rel,
    Punct,
    Open,
    Close,
}

#[derive(Clone, Copy)]
pub struct St {
    pub scale: f64,
    pub display: bool,
    pub level: u8,
}

impl St {
    pub fn new(display: bool) -> St {
        St {
            scale: 1.0,
            display,
            level: 0,
        }
    }

    fn script(self) -> St {
        St {
            scale: (self.scale * 0.7).max(0.5),
            display: false,
            level: self.level + 1,
        }
    }
}

fn space(a: Class, b: Class, st: St) -> f64 {
    use Class::*;
    let mu = match (a, b) {
        (Ord, Large) | (Large, Ord) | (Large, Large) | (Close, Large) => 3.0,
        (Ord, Func) | (Func, Ord) | (Func, Func) | (Close, Func) | (Large, Func) | (Func, Large) => 3.0,
        (Ord | Close | Func | Large, Bin) | (Bin, Ord | Func | Large | Open) => 4.0,
        (Ord | Close | Func | Large | Bin, Rel) | (Rel, Ord | Func | Large | Open) => 5.0,
        (Punct, _) => 3.0,
        _ => 0.0,
    };
    if st.level > 0 && mu > 3.0 {
        return 0.0;
    }
    mu * MU * st.scale
}

pub struct Out {
    pub boxed: LBox,
    pub errors: Vec<String>,
    pub rel_at: Option<f64>,
    pub breaks: Vec<f64>,
}

struct Cx {
    errors: Vec<String>,
    fit: Option<(f64, bool, f64)>,
    cells: Vec<Cell>,
    top: bool,
    rel_at: Option<f64>,
    breaks: Vec<f64>,
}

#[derive(Clone)]
struct Cell {
    row: usize,
    col: usize,
    text: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    d: f64,
}

struct Arrow {
    from: Row,
    to: Row,
    double: bool,
    sup: Option<Row>,
    sub: Option<Row>,
}

pub fn layout(row: &Row, display: bool) -> Out {
    let mut cx = Cx { errors: Vec::new(), fit: None, cells: Vec::new(), top: true, rel_at: None, breaks: Vec::new() };
    let boxed = cx.row(row, St::new(display));
    Out {
        boxed,
        errors: cx.errors,
        rel_at: cx.rel_at,
        breaks: cx.breaks,
    }
}

pub fn svg(row: &Row, display: bool) -> (String, Vec<String>) {
    let out = layout(row, display);
    (render(&out.boxed, display), out.errors)
}

pub fn svg_marks(row: &Row, display: bool) -> (String, Vec<String>, Vec<Mark>) {
    let out = layout(row, display);
    let marks = out
        .boxed
        .marks
        .iter()
        .map(|m| Mark { span: m.span, x: m.x, y: -(m.y + m.h), w: m.w, h: m.h, d: m.d })
        .collect();
    (render(&out.boxed, display), out.errors, marks)
}

struct Item {
    b: LBox,
    left: Class,
    right: Class,
}

impl Cx {
    fn row(&mut self, row: &Row, st: St) -> LBox {
        let top = std::mem::replace(&mut self.top, false);
        let mut items: Vec<Item> = Vec::new();
        for u in &row.units {
            let mut it = self.unit(u, st);
            let prev = items.last().map(|p| p.right);
            if it.left == Class::Bin
                && matches!(
                    prev,
                    None | Some(Class::Bin | Class::Rel | Class::Open | Class::Punct | Class::Large)
                )
            {
                it.left = Class::Ord;
                if it.right == Class::Bin {
                    it.right = Class::Ord;
                }
            }
            items.push(it);
        }
        if let Some(last) = items.last_mut() {
            if last.right == Class::Bin {
                last.right = Class::Ord;
                if last.left == Class::Bin {
                    last.left = Class::Ord;
                }
            }
        }
        let mut out = LBox::default();
        let mut prev: Option<Class> = None;
        for it in items {
            if let Some(p) = prev {
                out.w += space(p, it.left, st);
            }
            let x = out.w;
            if top && matches!(prev, Some(Class::Bin | Class::Rel | Class::Punct)) && it.left != Class::Punct {
                self.breaks.push(x);
            }
            if top && self.rel_at.is_none() && it.left == Class::Rel {
                self.rel_at = Some(x);
            }
            out.h = out.h.max(it.b.h);
            out.d = out.d.max(it.b.d);
            out.w += it.b.w;
            out.place(it.b, x, 0.0);
            prev = Some(it.right);
        }
        out
    }

    fn sign_class(c: char) -> Class {
        match c {
            '+' | '-' | '*' | '&' => Class::Bin,
            '=' | '<' | '>' | '~' | ':' => Class::Rel,
            ',' | ';' => Class::Punct,
            '[' | '{' => Class::Open,
            ']' | '}' => Class::Close,
            _ => Class::Ord,
        }
    }

    fn hole(st: St) -> LBox {
        let s = st.scale;
        let (w, h, t, m) = (480.0 * s, 620.0 * s, 28.0 * s, 50.0 * s);
        let mut out = LBox {
            w: w + 2.0 * m,
            h,
            ..LBox::default()
        };
        for (x, y, rw, rh) in [
            (m, 0.0, w, t),
            (m, h - t, w, t),
            (m, 0.0, t, h),
            (m + w - t, 0.0, t, h),
        ] {
            out.rule(x, y, rw, rh);
        }
        out
    }

    fn is_hole(r: &Row) -> bool {
        matches!(r.units.as_slice(), [u] if u.ops.is_empty() && u.base == Base::Nil)
    }

    fn text(&mut self, s: &str, st: St, span: Span) -> LBox {
        let mut out = LBox::default();
        let mut at = span.start + 1;
        let mut chars: Vec<(usize, usize, f64, f64)> = Vec::new();
        for c in s.chars() {
            let from = at;
            at += c.len_utf8();
            let x0 = out.w;
            if c == ' ' {
                out.w += 333.0 * st.scale;
                chars.push((from, at, x0, out.w - x0));
                continue;
            }
            let mut u = Unit::new(
                if c.is_ascii_digit() {
                    Base::Number(c.to_string())
                } else if c.is_alphabetic() {
                    Base::Letter(c)
                } else {
                    Base::Sign(c)
                },
                Span::default(),
            );
            if c.is_alphabetic() {
                u.ops.push(word_op("alphabet", "up"));
            }
            if let Ok(Some(b)) = build(&u) {
                let g = LBox::glyph(b.glyph, st.scale);
                let x = out.w;
                out.h = out.h.max(g.h);
                out.d = out.d.max(g.d);
                out.w += g.w;
                out.place(g, x, 0.0);
            }
            chars.push((from, at, x0, out.w - x0));
        }
        if span != Span::default() && span.end >= at {
            let (h, d) = (out.h.max(683.0 * st.scale), out.d.max(0.0));
            for (a, b, x, w) in chars {
                out.marks.push(Mark { span: Span::new(a, b), x, y: 0.0, w, h, d });
            }
            out.marks.push(Mark { span, x: 0.0, y: 0.0, w: out.w, h, d });
        }
        out
    }

    fn base(&mut self, u: &Unit, st: St) -> (LBox, Class, usize) {
        match &u.base {
            Base::Nil => (LBox::default(), Class::Ord, 0),
            Base::Var { .. } => (Self::hole(st), Class::Ord, 0),
            Base::Text(t) => (self.text(t, st, u.base_span), Class::Ord, 0),
            Base::Pair(r) => {
                if u.ops.first().is_some_and(|o| o.name == "grid") {
                    let aligns = u
                        .ops
                        .iter()
                        .find(|o| o.name == "align")
                        .map(words)
                        .unwrap_or_default();
                    let wide = u.ops.iter().any(|o| o.name == "connect");
                    let (g, cells) = self.grid(r, &aligns, wide, st);
                    self.cells = cells;
                    (g, Class::Ord, 1)
                } else if Self::is_hole(r) {
                    (Self::hole(st), Class::Ord, 0)
                } else {
                    let lead = u
                        .ops
                        .iter()
                        .take_while(|o| functor_core_glyph::is_glyph_op(&o.name))
                        .count();
                    if lead == 0 {
                        (self.row(r, st), Class::Ord, 0)
                    } else {
                        let spread = spread_glyph_ops(r, &u.ops[..lead]);
                        (self.row(&spread, st), Class::Ord, lead)
                    }
                }
            }
            Base::Name(n) if n == "rule" => {
                let mut b = LBox {
                    w: 500.0 * st.scale,
                    h: AXIS + RULE / 2.0 * st.scale,
                    d: 0.0,
                    ..LBox::default()
                };
                b.rule(0.0, AXIS - RULE / 2.0 * st.scale, 500.0 * st.scale, RULE * st.scale);
                (b, Class::Ord, 0)
            }
            Base::Letter(_) | Base::Number(_) | Base::Name(_) | Base::Sign(_) => match build(u) {
                Ok(Some(b)) => {
                    let class = match &u.base {
                        Base::Sign(c) => Self::sign_class(*c),
                        _ => Class::Ord,
                    };
                    let mut g = LBox::glyph(b.glyph.clone(), st.scale);
                    if b.glyph.italic && !u.ops[b.used..].iter().any(|o| o.name == "attach") {
                        g.w += italic_correction(&b.glyph) * st.scale;
                    }
                    (g, class, b.used)
                }
                Ok(None) => {
                    let t = match &u.base {
                        Base::Name(n) => n.clone(),
                        _ => String::new(),
                    };
                    self.errors.push(format!("No glyph for `{t}`."));
                    (self.text(&t, st, Span::default()), Class::Ord, 0)
                }
                Err(e) => {
                    self.errors.push(e.message);
                    let t = functor_prim::print_unit(&Unit::new(u.base.clone(), Span::default()));
                    (self.text(&t, st, Span::default()), Class::Ord, 0)
                }
            },
        }
    }

    fn unit(&mut self, u: &Unit, st: St) -> Item {
        let (mut b, class, used) = self.base(u, st);
        if let Some((need, radical, depth)) = self.fit.take() {
            b = self.fit_y(b, need, radical, depth, st);
        }
        if u.base_span != Span::default() && u.base_span != u.span {
            b.marks.push(Mark { span: u.base_span, x: 0.0, y: 0.0, w: b.w, h: b.h, d: b.d });
        }
        let mut left = class;
        let mut right = class;
        let mut large_side = false;
        let ops = &u.ops[used..];
        let mut i = 0;
        while i < ops.len() {
            let op = &ops[i];
            match op.name.as_str() {
                "role" => {
                    let w = words(op);
                    let c = match w.first().map(String::as_str) {
                        Some("func") => Class::Func,
                        Some("large") => Class::Large,
                        Some("rel") => Class::Rel,
                        Some("bin") => Class::Bin,
                        Some("punct") => Class::Punct,
                        Some("open") => Class::Open,
                        Some("close") => Class::Close,
                        Some("ord") => Class::Ord,
                        other => {
                            self.errors.push(format!(
                                "`{}` is not a role. Use func, large, rel, bin, punct, open, close or ord.",
                                other.unwrap_or("")
                            ));
                            Class::Ord
                        }
                    };
                    if c == Class::Large {
                        large_side = w.get(1).is_some_and(|s| s == "side");
                        if st.display {
                            b = b.scaled_about_axis(1.4);
                        }
                    }
                    left = c;
                    right = c;
                }
                "attach" => {
                    let a = op.input.as_ref().map(args).unwrap_or_default();
                    let anchor = a.first().and_then(word_of).unwrap_or_default();
                    let fit = a.get(2).and_then(word_of).is_some_and(|w| w == "fit");
                    let Some(what) = a.get(1) else {
                        self.errors.push("`.attach` needs an anchor and a unit.".into());
                        i += 1;
                        continue;
                    };
                    match anchor.as_str() {
                        "sup" | "sub" => {
                            let mut sup = None;
                            let mut sub = None;
                            if anchor == "sup" {
                                sup = Some(what.clone());
                            } else {
                                sub = Some(what.clone());
                            }
                            if let Some(next) = ops.get(i + 1) {
                                let na = next.input.as_ref().map(args).unwrap_or_default();
                                let nw = na.first().and_then(word_of).unwrap_or_default();
                                if next.name == "attach" && na.len() == 2 {
                                    if nw == "sup" && sup.is_none() {
                                        sup = na.get(1).cloned();
                                        i += 1;
                                    } else if nw == "sub" && sub.is_none() {
                                        sub = na.get(1).cloned();
                                        i += 1;
                                    }
                                }
                            }
                            let limits = right == Class::Large && st.display && !large_side;
                            b = self.scripts(b, sup.as_ref(), sub.as_ref(), limits, right == Class::Large, st);
                        }
                        "presup" | "presub" => {
                            let x = self.row(what, st.script());
                            b = self.prescript(b, x, anchor == "presup", st);
                        }
                        "top" | "bottom" | "over" | "under" => {
                            let small = matches!(anchor.as_str(), "over" | "under");
                            let ss = if small { st.script() } else { st };
                            let x = self.row(what, ss);
                            b = self.stack(b, x, matches!(anchor.as_str(), "top" | "over"), fit, small, st);
                        }
                        "center" | "around" => {
                            let x = self.row(what, st);
                            b = self.overlay(b, x, anchor == "around", fit, st);
                        }
                        "left" | "right" => {
                            let radical = starts_name(what, "radical");
                            let x = if fit && what.units.len() == 1 {
                                self.fit = Some((self.need(&b, radical, st), radical, b.d + 60.0 * st.scale));
                                let x = self.row(what, st);
                                self.fit = None;
                                x
                            } else {
                                self.row(what, st)
                            };
                            b = self.side(b, x, anchor == "left", fit, radical, st);
                            if anchor == "left" {
                                left = if fit { Class::Open } else { left };
                            } else {
                                right = if fit { Class::Close } else { right };
                            }
                            if radical {
                                left = Class::Ord;
                            }
                        }
                        "next" => {
                            let mut x = Vec::new();
                            for su in &what.units {
                                x.push(self.unit(su, st));
                            }
                            let first = x.first().map(|f| f.left).unwrap_or(Class::Ord);
                            let gap = if right == Class::Func {
                                if first == Class::Open { 0.0 } else { space(Class::Func, Class::Ord, st) }
                            } else if right == Class::Large {
                                space(Class::Large, Class::Ord, st)
                            } else {
                                0.0
                            };
                            let inner = self.row(what, st);
                            let xw = b.w + gap;
                            b.h = b.h.max(inner.h);
                            b.d = b.d.max(inner.d);
                            b.w = xw + inner.w;
                            b.place(inner, xw, 0.0);
                            right = x.last().map(|l| l.right).unwrap_or(Class::Ord);
                            if right == Class::Bin {
                                right = Class::Ord;
                            }
                        }
                        other => self.errors.push(format!(
                            "`{other}` is not an anchor. Use sup, sub, presup, presub, top, bottom, over, under, center, around, left, right or next."
                        )),
                    }
                }
                "grid" => self
                    .errors
                    .push("`.grid` goes on a bracket pair, first in the chain.".into()),
                "align" => {}
                "space" => {
                    let w = words(op);
                    let k = match w.first().map(String::as_str) {
                        Some("thin") => 3.0,
                        Some("med") => 4.0,
                        Some("thick") => 5.0,
                        Some("quad") => 18.0,
                        Some("qquad") => 36.0,
                        _ => {
                            self.errors.push(
                                "`.space` takes thin, med, thick, quad or qquad.".into(),
                            );
                            0.0
                        }
                    };
                    b.w += k * MU * st.scale;
                }
                "connect" => {}
                n if functor_core_glyph::is_glyph_op(n) => self.errors.push(format!(
                    "`.{n}` changes a glyph. Put it first in the chain of a symbol."
                )),
                n => self.errors.push(format!("`.{n}` is not a primitive operation.")),
            }
            i += 1;
        }
        if u.span != Span::default() {
            b.marks.push(Mark {
                span: u.span,
                x: 0.0,
                y: 0.0,
                w: b.w,
                h: b.h,
                d: b.d,
            });
        }
        if let Base::Pair(r) = &u.base {
            if u.ops.first().is_some_and(|o| o.name == "grid") {
                let arrows: Vec<&Op> = u.ops.iter().filter(|o| o.name == "connect").collect();
                if !arrows.is_empty() {
                    let cells = std::mem::take(&mut self.cells);
                    let _ = r;
                    b = self.connect(b, &cells, &arrows, st);
                }
            }
        }
        Item { b, left, right }
    }

    fn scripts(&mut self, b: LBox, sup: Option<&Row>, sub: Option<&Row>, limits: bool, large: bool, st: St) -> LBox {
        let s = st.scale;
        let ss = st.script();
        let sup_b = sup.map(|r| self.row(r, ss));
        let sub_b = sub.map(|r| self.row(r, ss));
        let mut out = LBox::default();
        if limits {
            let w = b.w.max(sup_b.as_ref().map_or(0.0, |x| x.w)).max(sub_b.as_ref().map_or(0.0, |x| x.w));
            out.w = w;
            out.h = b.h;
            out.d = b.d;
            let gap = 120.0 * s;
            if let Some(x) = sup_b {
                let y = b.h + gap + x.d;
                out.h = y + x.h;
                let xw = x.w;
                out.place(x, (w - xw) / 2.0, y);
            }
            if let Some(x) = sub_b {
                let y = -(b.d + gap + x.h);
                out.d = -y + x.d;
                let xw = x.w;
                out.place(x, (w - xw) / 2.0, y);
            }
            let bw = b.w;
            out.place(b, (w - bw) / 2.0, 0.0);
            return out;
        }
        let mut u = (if st.display { 410.0 } else { 360.0 } * s).max(b.h - 250.0 * s);
        let mut v = (160.0 * s).max(b.d + 60.0 * s);
        if large {
            u = u.max(b.h - 300.0 * s);
            v = v.max(b.d - 150.0 * s);
        }
        if let (Some(p), Some(q)) = (&sup_b, &sub_b) {
            let gap = (u - p.d) - (q.h - v);
            if gap < 160.0 * s {
                v += 160.0 * s - gap;
            }
        }
        out.h = b.h;
        out.d = b.d;
        let bw = b.w;
        out.w = bw;
        out.place(b, 0.0, 0.0);
        let sup_x = bw + 20.0 * s;
        if let Some(x) = sup_b {
            out.h = out.h.max(u + x.h);
            out.w = out.w.max(sup_x + x.w);
            out.place(x, sup_x, u);
        }
        if let Some(x) = sub_b {
            out.d = out.d.max(v + x.d);
            out.w = out.w.max(bw + 10.0 * s + x.w);
            out.place(x, bw + 10.0 * s, -v);
        }
        out.w += 30.0 * s;
        out
    }

    fn prescript(&mut self, b: LBox, x: LBox, up: bool, st: St) -> LBox {
        let s = st.scale;
        let mut out = LBox::default();
        let xw = x.w;
        let y = if up {
            (b.h * 0.6).max(300.0 * s)
        } else {
            -(160.0 * s).max(b.d + 60.0 * s)
        };
        let dx = if up { -xw * 0.6 } else { 0.0 };
        let shift = (xw + dx + 20.0 * s).max(0.0);
        out.h = b.h.max(y + x.h);
        out.d = b.d.max(-y + x.d);
        out.place(x, 0.0, y);
        let bw = b.w;
        out.place(b, shift, 0.0);
        out.w = shift + bw;
        out
    }

    fn stack(&mut self, b: LBox, x: LBox, above: bool, fit: bool, small: bool, st: St) -> LBox {
        let s = st.scale;
        let want = b.w.max(x.w);
        let x = if fit { self.stretch_x(x, want) } else { x };
        let (ix0, iy0, ix1, iy1) = x.ink();
        let (bx0, by0, bx1, by1) = b.ink();
        let (bx0, bx1) = if bx0.is_finite() { (bx0, bx1) } else { (0.0, b.w) };
        let gap = if small { 120.0 } else { 60.0 } * s;
        let mut out = LBox::default();
        let w = b.w.max(x.w);
        out.w = w;
        let bw = b.w;
        let (bh, bd) = (b.h, b.d);
        let bdx = (w - bw) / 2.0;
        out.h = bh;
        out.d = bd;
        out.place(b, bdx, 0.0);
        let centre = bdx + (bx0 + bx1) / 2.0;
        let xc = if ix0.is_finite() { (ix0 + ix1) / 2.0 } else { x.w / 2.0 };
        let xx = centre - xc;
        if above {
            let top = if by1.is_finite() { by1.max(if small { bh } else { 0.0 }) } else { bh };
            let low = if iy0.is_finite() { iy0 } else { -x.d };
            let y = top + gap - low;
            out.h = out.h.max(y + if iy1.is_finite() { iy1 } else { x.h });
            out.place(x, xx, y);
        } else {
            let bottom = if by0.is_finite() { by0.min(if small { -bd } else { 0.0 }) } else { -bd };
            let high = if iy1.is_finite() { iy1 } else { x.h };
            let y = bottom - gap - high;
            out.d = out.d.max(-(y + if iy0.is_finite() { iy0 } else { -x.d }));
            out.place(x, xx, y);
        }
        out
    }

    fn overlay(&mut self, b: LBox, x: LBox, around: bool, fit: bool, st: St) -> LBox {
        let s = st.scale;
        let pad = 80.0 * s;
        let mut out = LBox::default();
        if around {
            let x = if fit {
                let (ix0, iy0, ix1, iy1) = x.ink();
                let (iw, ih) = (ix1 - ix0, iy1 - iy0);
                let tw = b.w + 2.0 * pad;
                let th = b.h + b.d + 2.0 * pad;
                if iw > 0.0 && ih > 0.0 {
                    scale_box(x, tw / iw, th / ih)
                } else {
                    x
                }
            } else {
                x
            };
            let (ix0, iy0, ix1, iy1) = x.ink();
            let w = b.w.max(ix1 - ix0);
            let cx = (ix0 + ix1) / 2.0;
            let cy = (iy0 + iy1) / 2.0;
            let bcy = (b.h - b.d) / 2.0;
            out.w = w;
            out.h = b.h.max(iy1 - cy + bcy);
            out.d = b.d.max(-(iy0 - cy + bcy));
            let bw = b.w;
            out.place(b, (w - bw) / 2.0, 0.0);
            out.place(x, w / 2.0 - cx, bcy - cy);
            return out;
        }
        let x = if fit { self.stretch_x(x, b.w) } else { x };
        let (ix0, _, ix1, _) = x.ink();
        let xc = if ix0.is_finite() { (ix0 + ix1) / 2.0 } else { x.w / 2.0 };
        let w = b.w.max(x.w);
        out.w = w;
        out.h = b.h.max(x.h);
        out.d = b.d.max(x.d);
        let bw = b.w;
        out.place(b, (w - bw) / 2.0, 0.0);
        out.place(x, w / 2.0 - xc, 0.0);
        out
    }

    fn stretch_x(&mut self, x: LBox, want: f64) -> LBox {
        let (ix0, _, ix1, _) = x.ink();
        let iw = ix1 - ix0;
        if iw.is_nan() || iw <= 0.0 || want <= iw {
            return x;
        }
        if x.items.len() == 1 {
            if let (a, Draw::Rule(_, h)) = &x.items[0] {
                let mut out = LBox { w: want, h: x.h, d: x.d, ..LBox::default() };
                let y = a.0[5];
                out.rule(0.0, y, want, *h);
                return out;
            }
            if let (a, Draw::G(g)) = &x.items[0] {
                let k = a.0[0];
                let gw = ink(g);
                let factor = want / ((gw.2 - gw.0) * k);
                let ng = deform::grown(g, Axis::X, factor);
                let ni = ng.ink_box();
                let mut out = LBox {
                    w: want.max(ng.w * k),
                    h: x.h,
                    d: x.d,
                    ..LBox::default()
                };
                out.items.push((
                    Affine::scale(k, k).then(Affine::translate(-ni.0 * k + (out.w - (ni.2 - ni.0) * k) / 2.0, a.0[5])),
                    Draw::G(ng),
                ));
                return out;
            }
        }
        x
    }

    fn side(&mut self, b: LBox, x: LBox, left: bool, fit: bool, radical: bool, st: St) -> LBox {
        let s = st.scale;
        let _ = fit;
        let mut out = LBox::default();
        let (xw, bw) = (x.w, b.w);
        out.h = b.h.max(x.h);
        out.d = b.d.max(x.d);
        if left {
            let gap = if radical { 30.0 * s } else { 0.0 };
            if radical {
                let (_, _, ix1, iy1) = x.ink();
                let top = iy1;
                let bar_w = bw + 60.0 * s;
                out.rule(ix1 - 10.0 * s, top - RULE * s, bar_w, RULE * s);
                out.h = out.h.max(top);
            }
            out.place(x, 0.0, 0.0);
            out.place(b, xw + gap, 0.0);
            out.w = xw + gap + bw + if radical { 40.0 * s } else { 0.0 };
        } else {
            out.place(b, 0.0, 0.0);
            out.place(x, bw, 0.0);
            out.w = bw + xw;
        }
        out
    }

    fn need(&self, b: &LBox, radical: bool, st: St) -> f64 {
        let s = st.scale;
        if radical {
            b.h + b.d + 170.0 * s
        } else {
            2.0 * (b.h - AXIS * s).max(b.d + AXIS * s) + 120.0 * s
        }
    }

    fn fit_y(&mut self, x: LBox, need: f64, radical: bool, depth: f64, st: St) -> LBox {
        let s = st.scale;
        if x.items.len() != 1 {
            return x;
        }
        let (a, Draw::G(g)) = &x.items[0] else {
            return x;
        };
        let k = a.0[0];
        if radical {
            let (_, iy0, _, iy1) = ink(g);
            let ih = (iy1 - iy0) * k;
            let (ng, km) = if need > ih {
                (deform::grown(g, Axis::Y, need / ih), k)
            } else {
                (g.clone(), k * need / ih)
            };
            let ni = ng.ink_box();
            let ty = -depth - ni.1 * km;
            return LBox {
                w: ng.w * km,
                h: ty + ni.3 * km,
                d: depth,
                items: vec![(Affine::scale(km, km).then(Affine::translate(0.0, ty)), Draw::G(ng))],
                marks: Vec::new(),
            };
        }
        let have = (g.h + g.d) * k;
        if need <= have * 1.02 {
            return x;
        }
        let sy = need / have;
        let (m, rest) = if radical { (1.0, sy) } else { deform::fence_split(sy) };
        let ng = deform::grown(g, Axis::Y, rest);
        let km = k * m;
        let ty = if radical {
            -depth + ng.d * km
        } else {
            AXIS * s - (ng.h - ng.d) / 2.0 * km
        };
        LBox {
            w: ng.w * km,
            h: ty + ng.h * km,
            d: -(ty - ng.d * km),
            items: vec![(Affine::scale(km, km).then(Affine::translate(0.0, ty)), Draw::G(ng))],
            marks: Vec::new(),
        }
    }

    fn grid(&mut self, r: &Row, aligns: &[String], wide: bool, st: St) -> (LBox, Vec<Cell>) {
        let s = st.scale;
        let texts: Vec<Vec<String>> = cells(r)
            .iter()
            .map(|row| row.iter().map(|c| functor_prim::print(&functor_prim::plain(c))).collect())
            .collect();
        let rows: Vec<Vec<LBox>> = cells(r)
            .iter()
            .map(|row| row.iter().map(|c| self.row(c, st)).collect())
            .collect();
        let ncols = rows.iter().map(Vec::len).max().unwrap_or(0);
        let mut widths = vec![0.0f64; ncols];
        for row in &rows {
            for (j, b) in row.iter().enumerate() {
                widths[j] = widths[j].max(b.w);
            }
        }
        let (sh, sd) = if ncols > 1 { (700.0 * s, 250.0 * s) } else { (0.0, 0.0) };
        let heights: Vec<(f64, f64)> = rows
            .iter()
            .map(|row| row.iter().fold((sh, sd), |(h, d), b| (h.max(b.h), d.max(b.d))))
            .collect();
        let gap = if wide { 900.0 } else if ncols > 1 { 250.0 } else { 300.0 } * s;
        let col_gap = if wide { 1600.0 } else { 650.0 } * s;
        let mut found = Vec::new();
        let n = heights.len();
        let mut tops = Vec::with_capacity(n);
        let mut y = 0.0;
        for (i, (h, d)) in heights.iter().enumerate() {
            if i > 0 {
                y -= gap;
            }
            tops.push(y);
            y -= h + d;
        }
        let total = -y;
        let middle = if n.is_multiple_of(2) && n > 0 {
            let k = n / 2;
            let bottom_k = tops[k - 1] - heights[k - 1].0 - heights[k - 1].1;
            (bottom_k + tops[k]) / 2.0
        } else if n > 0 {
            let k = n / 2;
            tops[k] - (heights[k].0 + heights[k].1) / 2.0
        } else {
            0.0
        };
        let lift = AXIS * s - middle;
        let mut out = LBox::default();
        for (i, row) in rows.into_iter().enumerate() {
            let base = tops[i] - heights[i].0 + lift;
            let mut x = 0.0;
            for (j, b) in row.into_iter().enumerate() {
                let w = widths[j];
                let al = aligns.get(j).or(aligns.last()).map(String::as_str).unwrap_or("center");
                let dx = match al {
                    "left" => 0.0,
                    "right" => w - b.w,
                    _ => (w - b.w) / 2.0,
                };
                found.push(Cell {
                    row: i,
                    col: j,
                    text: texts[i][j].clone(),
                    x: x + dx,
                    y: base,
                    w: b.w,
                    h: b.h,
                    d: b.d,
                });
                out.place(b, x + dx, base);
                x += w + col_gap;
            }
        }
        out.w = widths.iter().sum::<f64>() + col_gap * ncols.saturating_sub(1) as f64;
        if ncols == 1 {
            out.w += 120.0 * s;
            let shift = 60.0 * s;
            out.items.iter_mut().for_each(|(a, _)| *a = a.then(Affine::translate(shift, 0.0)));
            out.marks.iter_mut().for_each(|m| m.x += shift);
            found.iter_mut().for_each(|c| c.x += shift);
        }
        out.h = lift;
        out.d = total - lift;
        (out, found)
    }

    fn connect(&mut self, mut b: LBox, cells: &[Cell], ops: &[&Op], st: St) -> LBox {
        let s = st.scale;
        let mut arrows = Vec::new();
        for op in ops {
            let input = op.input.clone().unwrap_or_default();
            let a = args(&input);
            if a.len() == 3 {
                let (double, sup, sub) = arrow_parts(&a[2].units);
                arrows.push(Arrow { from: a[0].clone(), to: a[1].clone(), double, sup, sub });
                continue;
            }
            let inner = match input.units.as_slice() {
                [u] if u.ops.is_empty() => match &u.base {
                    Base::Pair(r) => r.clone(),
                    _ => input.clone(),
                },
                _ => input.clone(),
            };
            for r in args(&inner) {
                if r.units.len() < 3 {
                    self.errors.push("An arrow is written FROM arrow TO, such as `A ->^f B`.".into());
                    continue;
                }
                let n = r.units.len();
                let (double, sup, sub) = arrow_parts(&r.units[1..n - 1]);
                arrows.push(Arrow {
                    from: Row::new(vec![r.units[0].clone()]),
                    to: Row::new(vec![r.units[n - 1].clone()]),
                    double,
                    sup,
                    sub,
                });
            }
        }
        for a in arrows {
            let (Some(p), Some(q)) = (self.cell(cells, &a.from), self.cell(cells, &a.to)) else {
                continue;
            };
            let c = |c: &Cell| (c.x + c.w / 2.0, c.y + (c.h - c.d) / 2.0);
            let (p0, q0) = (c(p), c(q));
            let (dx, dy) = (q0.0 - p0.0, q0.1 - p0.1);
            let len = (dx * dx + dy * dy).sqrt();
            if len < 1.0 {
                continue;
            }
            let (ux, uy) = (dx / len, dy / len);
            let pad = 120.0 * s;
            let exit = |c: &Cell, sx: f64, sy: f64| {
                let hw = c.w / 2.0 + pad;
                let hh = (c.h + c.d) / 2.0 + pad;
                let tx = if sx.abs() > 1e-9 { hw / sx.abs() } else { f64::INFINITY };
                let ty = if sy.abs() > 1e-9 { hh / sy.abs() } else { f64::INFINITY };
                tx.min(ty)
            };
            let t0 = exit(p, ux, uy);
            let t1 = exit(q, ux, uy);
            let a0 = (p0.0 + ux * t0, p0.1 + uy * t0);
            let a1 = (q0.0 - ux * t1, q0.1 - uy * t1);
            let (nx, ny) = (-uy, ux);
            let offs: &[f64] = if a.double { &[-45.0, 45.0] } else { &[0.0] };
            for o in offs {
                let o = o * s;
                b.items.push((
                    Affine::translate(0.0, 0.0),
                    Draw::Line(a0.0 + nx * o, a0.1 + ny * o, a1.0 + nx * o, a1.1 + ny * o),
                ));
            }
            if !a.double {
                let hl = 160.0 * s;
                for side in [-1.0, 1.0] {
                    let (hx, hy) = (
                        a1.0 - ux * hl + nx * side * hl * 0.6,
                        a1.1 - uy * hl + ny * side * hl * 0.6,
                    );
                    b.items.push((Affine::translate(0.0, 0.0), Draw::Line(hx, hy, a1.0, a1.1)));
                }
            }
            let mid = ((a0.0 + a1.0) / 2.0, (a0.1 + a1.1) / 2.0);
            for (lab, sign) in [(a.sup, 1.0), (a.sub, -1.0)] {
                let Some(lab) = lab else { continue };
                let l = self.row(&lab, st.script());
                let half = ((l.w * nx).abs() + ((l.h + l.d) * ny).abs()) / 2.0 + 90.0 * s;
                let cx = mid.0 + nx * sign * half;
                let cy = mid.1 + ny * sign * half;
                let lx = cx - l.w / 2.0;
                let ly = cy - (l.h - l.d) / 2.0;
                b.h = b.h.max(ly + l.h);
                b.d = b.d.max(-(ly - l.d));
                b.place(l, lx, ly);
            }
        }
        b
    }

    fn cell<'c>(&mut self, cells: &'c [Cell], name: &Row) -> Option<&'c Cell> {
        let text = functor_prim::print(&functor_prim::plain(name));
        if let Some((r, c)) = text.split_once('.') {
            if let (Ok(r), Ok(c)) = (r.parse::<usize>(), c.parse::<usize>()) {
                let hit = cells.iter().find(|x| x.row + 1 == r && x.col + 1 == c);
                if hit.is_none() {
                    self.errors.push(format!("There is no cell {text}."));
                }
                return hit;
            }
        }
        let hits: Vec<&Cell> = cells.iter().filter(|x| x.text == text).collect();
        match hits.as_slice() {
            [one] => Some(one),
            [] => {
                self.errors.push(format!("No cell holds `{text}`. Name a cell by its content or by its place, such as `1.2`."));
                None
            }
            _ => {
                self.errors.push(format!("`{text}` is in more than one cell. Name the cell by its place, such as `1.2`."));
                None
            }
        }
    }
}

fn arrow_parts(units: &[Unit]) -> (bool, Option<Row>, Option<Row>) {
    let mut double = false;
    let mut sup = None;
    let mut sub = None;
    for u in units {
        match &u.base {
            Base::Sign('=') => double = true,
            Base::Name(n) if n == "eq" || n == "Rightarrow" || n == "implies" => double = true,
            _ => {}
        }
        for o in &u.ops {
            if o.name != "attach" {
                continue;
            }
            let a = o.input.as_ref().map(args).unwrap_or_default();
            match a.first().and_then(word_of).as_deref() {
                Some("sup") => sup = a.get(1).cloned(),
                Some("sub") => sub = a.get(1).cloned(),
                _ => {}
            }
        }
    }
    (double, sup, sub)
}

fn scale_box(x: LBox, kx: f64, ky: f64) -> LBox {
    let (ix0, iy0, _, _) = x.ink();
    let t = Affine::translate(-ix0, -iy0)
        .then(Affine::scale(kx, ky))
        .then(Affine::translate(ix0, iy0));
    LBox {
        w: x.w * kx,
        h: x.h * ky,
        d: x.d * ky,
        items: x.items.into_iter().map(|(a, d)| (a.then(t), d)).collect(),
        marks: Vec::new(),
    }
}

fn spread_glyph_ops(r: &Row, ops: &[Op]) -> Row {
    Row {
        units: r
            .units
            .iter()
            .map(|u| {
                let mut v = u.clone();
                if let Base::Pair(inner) = &u.base {
                    if !u.ops.first().is_some_and(|o| o.name == "grid") {
                        v.base = Base::Pair(spread_glyph_ops(inner, ops));
                        return v;
                    }
                }
                let lead = u.ops.iter().take_while(|o| functor_core_glyph::is_glyph_op(&o.name)).count();
                let mut new_ops = u.ops[..lead].to_vec();
                new_ops.extend(ops.iter().cloned());
                new_ops.extend(u.ops[lead..].iter().cloned());
                v.ops = new_ops;
                v
            })
            .collect(),
        span: r.span,
    }
}

fn word_op(name: &str, w: &str) -> Op {
    Op {
        name: name.into(),
        input: Some(Row::new(vec![Unit::new(Base::Name(w.into()), Span::default())])),
        span: Span::default(),
    }
}

fn word_of(r: &Row) -> Option<String> {
    match r.units.as_slice() {
        [u] if u.ops.is_empty() => match &u.base {
            Base::Name(w) => Some(w.clone()),
            Base::Letter(c) => Some(c.to_string()),
            _ => None,
        },
        _ => {
            let mut s = String::new();
            for u in &r.units {
                match (&u.base, u.ops.is_empty()) {
                    (Base::Letter(c), true) => s.push(*c),
                    (Base::Name(w), true) => s.push_str(w),
                    _ => return None,
                }
            }
            (!s.is_empty()).then_some(s)
        }
    }
}

fn words(op: &Op) -> Vec<String> {
    op.input
        .as_ref()
        .map(args)
        .unwrap_or_default()
        .iter()
        .filter_map(word_of)
        .collect()
}

fn starts_name(r: &Row, n: &str) -> bool {
    matches!(r.units.as_slice(), [u] if u.base == Base::Name(n.into()))
}

fn italic_correction(g: &Rc<Glyph>) -> f64 {
    let (_, _, x1, _) = ink(g);
    if x1.is_finite() {
        (x1 - g.w).max(0.0)
    } else {
        0.0
    }
}

fn f(x: f64) -> String {
    let t = (x * 10.0).round() as i64;
    let (sign, a) = if t < 0 { ("-", -t) } else { ("", t) };
    if a % 10 == 0 {
        if a == 0 { "0".to_string() } else { format!("{sign}{}", a / 10) }
    } else {
        format!("{sign}{}.{}", a / 10, a % 10)
    }
}

pub fn stack(rows: Vec<(LBox, Option<f64>)>) -> LBox {
    let gap = 450.0;
    let anchor = rows.iter().filter_map(|r| r.1).fold(0.0f64, f64::max);
    let lefts: Vec<f64> = rows.iter().map(|(_, r)| match r { Some(x) => anchor - x, None => 0.0 }).collect();
    let aligned = rows.iter().any(|r| r.1.is_some()) && rows.len() > 1;
    let width = rows
        .iter()
        .zip(&lefts)
        .map(|((b, _), l)| if aligned { l + b.w } else { b.w })
        .fold(0.0f64, f64::max);
    let mut out = LBox::default();
    let mut y = 0.0;
    let n = rows.len();
    for (i, ((b, r), l)) in rows.into_iter().zip(lefts).enumerate() {
        if i > 0 {
            y -= b.h + gap;
        } else {
            out.h = b.h;
        }
        let x = if aligned && r.is_some() { l } else { (width - b.w) / 2.0 };
        let bd = b.d;
        out.place(b, x, y);
        if i + 1 == n {
            out.d = -y + bd;
        }
        y -= bd;
    }
    out.w = width;
    out
}

fn ink(g: &Rc<Glyph>) -> (f64, f64, f64, f64) {
    INK.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() > 50000 {
            c.clear();
        }
        c.entry(Rc::as_ptr(g) as usize).or_insert_with(|| (g.clone(), g.ink_box())).1
    })
}

thread_local! {
    static INK: std::cell::RefCell<std::collections::HashMap<usize, InkEntry>> = Default::default();
    static GLYPH_SVG: std::cell::RefCell<std::collections::HashMap<usize, (Rc<Glyph>, String)>> = Default::default();
}

pub fn render_pieces(b: &LBox, cuts: &[f64]) -> Vec<String> {
    let mut edges = vec![0.0];
    edges.extend(cuts.iter().copied().filter(|&c| c > 0.0 && c < b.w));
    edges.push(b.w);
    let mut parts: Vec<LBox> = edges
        .windows(2)
        .map(|e| LBox { w: e[1] - e[0], h: b.h, d: b.d, items: Vec::new(), marks: Vec::new() })
        .collect();
    for (a, d) in &b.items {
        let x = a.0[4];
        let k = edges[1..edges.len() - 1].iter().filter(|&&c| x >= c - 1.0).count();
        let t = Affine::translate(-edges[k], 0.0);
        parts[k].items.push((a.then(t), d.clone()));
    }
    parts.iter().map(|p| render(p, false)).collect()
}

type InkEntry = (Rc<Glyph>, (f64, f64, f64, f64));

pub fn render(b: &LBox, display: bool) -> String {
    let pad = 40.0;
    let (w, h, d) = (b.w.max(1.0), b.h.max(0.0), b.d.max(0.0));
    let mut body = String::new();
    let flip = Affine([1.0, 0.0, 0.0, -1.0, 0.0, 0.0]);
    for (a, draw) in &b.items {
        match draw {
            Draw::G(g) => {
                let m = a.then(flip).0;
                body.push_str(&format!(
                    "<g transform=\"matrix({} {} {} {} {} {})\">",
                    f(m[0]), f(m[1]), f(m[2]), f(m[3]), f(m[4]), f(m[5])
                ));
                GLYPH_SVG.with(|c| {
                    let mut c = c.borrow_mut();
                    if c.len() > 20000 {
                        c.clear();
                    }
                    let e = c.entry(Rc::as_ptr(g) as usize).or_insert_with(|| {
                        let mut s = String::new();
                        g.to_svg_group(&mut s, Affine([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
                        (g.clone(), s)
                    });
                    body.push_str(&e.1);
                });
                body.push_str("</g>");
            }
            Draw::Rule(rw, rh) => {
                let m = a.then(flip).0;
                body.push_str(&format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>",
                    f(m[4]),
                    f(m[5] - rh),
                    f(*rw),
                    f(*rh)
                ));
            }
            Draw::Line(x0, y0, x1, y1) => {
                let t = a.then(flip);
                let (p0, p1) = (t.apply(*x0, *y0), t.apply(*x1, *y1));
                body.push_str(&format!(
                    "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"currentColor\" stroke-width=\"{}\" stroke-linecap=\"round\"/>",
                    f(p0.0), f(p0.1), f(p1.0), f(p1.1), f(RULE)
                ));
            }
        }
    }
    let total = h + d + 2.0 * pad;
    format!(
        "<svg class=\"fn-math{}\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 {} {} {}\" style=\"width:{}em;height:{}em;vertical-align:{}em\" fill=\"currentColor\" aria-hidden=\"true\">{}</svg>",
        if display { " fn-display-math" } else { "" },
        f(-h - pad),
        f(w),
        f(total),
        f(w / 1000.0),
        f(total / 1000.0),
        f(-(d + pad) / 1000.0),
        body
    )
}
