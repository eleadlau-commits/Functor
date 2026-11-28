use std::collections::HashMap;
use std::fmt::{self, Display, Write};
use std::rc::Rc;

use crate::glyph::{Affine, Shape, STROKE};
use crate::math::Paint;
use crate::page::{Draw, Layout};
use crate::render::escape;
use crate::text::{self, Style};

#[derive(PartialEq, Eq, Hash)]
enum Key {
    Static(usize),
    Shared(usize),
    Text(usize, u16),
    Owned(String),
}

struct Defs {
    index: usize,
    ids: HashMap<Key, usize>,
    keep: Vec<Rc<str>>,
    out: String,
}

struct Id(usize, usize);

impl Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "fp{}-{}", self.0, self.1)
    }
}

impl Defs {
    fn add(&mut self, key: Key, d: &str) -> Id {
        let next = self.ids.len();
        let index = self.index;
        let i = *self.ids.entry(key).or_insert_with(|| {
            let _ = write!(self.out, "<path id=\"{}\" d=\"{d}\"/>", Id(index, next));
            next
        });
        Id(index, i)
    }

    fn of_static(&mut self, d: &'static str) -> Id {
        self.add(Key::Static(d.as_ptr() as usize), d)
    }

    fn of_shared(&mut self, d: &Rc<str>) -> Id {
        let key = Key::Shared(Rc::as_ptr(d) as *const u8 as usize);
        if !self.ids.contains_key(&key) {
            self.keep.push(d.clone());
        }
        self.add(key, d)
    }

    fn of_text(&mut self, font: usize, gid: u16, d: &str) -> Id {
        self.add(Key::Text(font, gid), d)
    }

    fn of_owned(&mut self, d: &str) -> Id {
        if let Some(&i) = self.ids.get(&Key::Owned(d.to_string())) {
            return Id(self.index, i);
        }
        self.add(Key::Owned(d.to_string()), d)
    }
}

#[derive(Clone, Copy)]
struct Num(f64);

impl Display for Num {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let r = (self.0 * 1000.0).round() / 1000.0;
        if r == r.trunc() {
            write!(f, "{}", r as i64)
        } else {
            write!(f, "{r}")
        }
    }
}

fn num(v: f64) -> Num {
    Num(v)
}

fn rgb(c: [f32; 3]) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c[0]), b(c[1]), b(c[2]))
}

struct Mat(Affine);

impl Display for Mat {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let m = self.0 .0.map(num);
        write!(f, "matrix({} {} {} {} {} {})", m[0], m[1], m[2], m[3], m[4], m[5])
    }
}

fn mat(a: Affine) -> Mat {
    Mat(a)
}

pub fn pages(layout: &Layout) -> Vec<String> {
    layout.pages.iter().enumerate().map(|(i, p)| page(layout, &p.draws, i)).collect()
}

pub fn page(layout: &Layout, draws: &[Draw], index: usize) -> String {
    let (w, h) = (num(layout.width), num(layout.height));
    let mut defs = Defs { index, ids: HashMap::new(), keep: Vec::new(), out: String::new() };
    let mut body = String::new();
    let mut depth = 0usize;
    let mut ghost = None;
    for d in draws {
        if matches!(d, Draw::Block { .. } | Draw::EndBlock) {
            flush(&mut ghost, &mut body);
        }
        match d {
            Draw::Block { from, to, x, y, w, h } => {
                let _ = write!(
                    body,
                    "<g class=\"fn-block\" data-fn-line=\"{from}\" data-fn-end-line=\"{to}\"><rect class=\"fn-hit\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"transparent\"/>",
                    num(*x),
                    num(*y),
                    num(*w),
                    num(*h)
                );
                depth += 1;
            }
            Draw::EndBlock if depth > 0 => {
                body.push_str("</g>");
                depth -= 1;
            }
            _ => draw(d, &mut defs, &mut body, &mut ghost),
        }
    }
    flush(&mut ghost, &mut body);
    for _ in 0..depth {
        body.push_str("</g>");
    }
    format!(
        "<svg class=\"fn-page\" xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" viewBox=\"0 0 {w} {h}\" width=\"{w}pt\" height=\"{h}pt\" role=\"img\" aria-label=\"Page {}\"><defs>{}</defs><rect width=\"{w}\" height=\"{h}\" fill=\"#fff\"/><g transform=\"matrix(1 0 0 -1 0 {h})\">{body}</g></svg>",
        index + 1,
        defs.out
    )
}

struct Ghost {
    x: f64,
    y: f64,
    end: f64,
    size: f64,
    style: Style,
    s: String,
}

fn flush(ghost: &mut Option<Ghost>, out: &mut String) {
    let Some(g) = ghost.take() else { return };
    let _ = write!(
        out,
        "<text class=\"fn-ghost\" transform=\"matrix(1 0 0 -1 {} {})\" font-size=\"{}\" textLength=\"{}\" lengthAdjust=\"spacingAndGlyphs\" fill=\"transparent\"{}{}{}>{}</text>",
        num(g.x),
        num(g.y),
        num(g.size),
        num(g.end - g.x),
        if g.style.mono { " font-family=\"Functor LM Mono, monospace\"" } else { " font-family=\"Functor LM, serif\"" },
        if g.style.italic { " font-style=\"italic\"" } else { "" },
        if g.style.bold { " font-weight=\"bold\"" } else { "" },
        escape(&g.s)
    );
}

fn draw(d: &Draw, defs: &mut Defs, out: &mut String, ghost: &mut Option<Ghost>) {
    if !matches!(d, Draw::Text { .. }) {
        flush(ghost, out);
    }
    match d {
        Draw::Block { .. } | Draw::EndBlock => {}
        Draw::Rect { x, y, w, h, color } => {
            let _ = write!(out, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"{}\"/>", num(*x), num(*y), num(*w), num(*h), rgb(*color));
        }
        Draw::Qed { x, y, a, color } => {
            let t = 0.4;
            let _ = write!(
                out,
                "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"{t}\"/>",
                num(x + t / 2.0),
                num(y + t / 2.0),
                num(a - t),
                num(a - t),
                rgb(*color)
            );
        }
        Draw::Text { x, y, s, style, size, scale, color } => {
            let glyphs = text::shape(s, *style);
            if glyphs.is_empty() {
                return;
            }
            let font = text::font_index(*style);
            let _ = write!(out, "<g fill=\"{}\">", rgb(*color));
            let mut pen = 0.0;
            for (gid, adv, _) in glyphs {
                let (path, upem) = text::glyph_outline(font, gid);
                if !path.is_empty() {
                    let id = defs.of_text(font, gid, &path);
                    let k = size / upem;
                    let tf = Affine([k * scale, 0.0, 0.0, k, x + pen * size * scale, *y]);
                    let _ = write!(out, "<use xlink:href=\"#{id}\" transform=\"{}\"/>", mat(tf));
                }
                pen += adv;
            }
            out.push_str("</g>");
            let end = x + pen * size * scale;
            match ghost {
                Some(g) if g.y == *y && g.size == *size && g.style == *style && (g.end - x).abs() < 0.05 => {
                    g.s.push_str(s);
                    g.end = end;
                }
                _ => {
                    flush(ghost, out);
                    *ghost = Some(Ghost { x: *x, y: *y, end, size: *size, style: *style, s: s.clone() });
                }
            }
        }
        Draw::Math { x, y, size, lbox, color, label } => {
            let k = *size / 1000.0;
            let base = Affine([k, 0.0, 0.0, k, *x, *y]);
            let c = rgb(*color);
            if let Some(l) = label {
                let _ = write!(
                    out,
                    "<svg class=\"fn-math\" role=\"img\" aria-label=\"{l}\" overflow=\"visible\"><rect class=\"fn-hit\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"transparent\"/>",
                    num(*x),
                    num(y - lbox.d * k),
                    num(lbox.w * k),
                    num((lbox.h + lbox.d) * k)
                );
            }
            let _ = write!(out, "<g fill=\"{c}\" stroke=\"{c}\">");
            lbox.paint(&mut |p| match p {
                Paint::Rule(a, w, h) => {
                    let _ = write!(out, "<rect width=\"{}\" height=\"{}\" stroke=\"none\" transform=\"{}\"/>", num(w), num(h), mat(a.then(base)));
                }
                Paint::Glyph(a, g) => {
                    for it in &g.items {
                        let tf = mat(it.tf.then(a).then(base));
                        match &it.shape {
                            Shape::Font(p) => {
                                let id = defs.of_static(p);
                                fill(out, id, it.bold, tf)
                            }
                            Shape::Outline(p) => {
                                let id = defs.of_shared(p);
                                fill(out, id, it.bold, tf)
                            }
                            Shape::Stroke(p) => {
                                let id = defs.of_owned(p);
                                let _ = write!(
                                    out,
                                    "<use xlink:href=\"#{id}\" transform=\"{tf}\" fill=\"none\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                                    num(STROKE)
                                );
                            }
                        }
                    }
                }
            });
            out.push_str("</g>");
            if label.is_some() {
                out.push_str("</svg>");
            }
        }
    }
}

fn fill(out: &mut String, id: Id, bold: bool, tf: Mat) {
    if bold {
        let _ = write!(out, "<use xlink:href=\"#{id}\" transform=\"{tf}\" stroke-width=\"30\" stroke-linejoin=\"round\"/>");
    } else {
        let _ = write!(out, "<use xlink:href=\"#{id}\" transform=\"{tf}\" stroke=\"none\"/>");
    }
}
