use std::collections::HashMap;
use std::fmt::Write;

use crate::glyph::{Affine, Shape, STROKE};
use crate::math::Paint;
use crate::page::{Draw, Layout};
use crate::text;

struct Defs {
    prefix: String,
    ids: HashMap<String, usize>,
    out: String,
}

impl Defs {
    fn id(&mut self, d: &str) -> String {
        let next = self.ids.len();
        let i = *self.ids.entry(d.to_string()).or_insert_with(|| {
            let _ = write!(self.out, "<path id=\"{}{next}\" d=\"{d}\"/>", self.prefix);
            next
        });
        format!("{}{i}", self.prefix)
    }
}

fn num(v: f64) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    if r == r.trunc() {
        format!("{}", r as i64)
    } else {
        format!("{r}")
    }
}

fn rgb(c: [f32; 3]) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{:02x}{:02x}{:02x}", b(c[0]), b(c[1]), b(c[2]))
}

fn mat(a: Affine) -> String {
    let m = a.0.map(num);
    format!("matrix({} {} {} {} {} {})", m[0], m[1], m[2], m[3], m[4], m[5])
}

pub fn pages(layout: &Layout) -> Vec<String> {
    layout.pages.iter().enumerate().map(|(i, p)| page(layout, &p.draws, i)).collect()
}

fn page(layout: &Layout, draws: &[Draw], index: usize) -> String {
    let (w, h) = (num(layout.width), num(layout.height));
    let mut defs = Defs { prefix: format!("fp{index}-"), ids: HashMap::new(), out: String::new() };
    let mut body = String::new();
    for d in draws {
        draw(d, &mut defs, &mut body);
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" viewBox=\"0 0 {w} {h}\" width=\"{w}pt\" height=\"{h}pt\" role=\"img\" aria-label=\"Page {}\"><defs>{}</defs><rect width=\"{w}\" height=\"{h}\" fill=\"#fff\"/><g transform=\"matrix(1 0 0 -1 0 {h})\">{body}</g></svg>",
        index + 1,
        defs.out
    )
}

fn draw(d: &Draw, defs: &mut Defs, out: &mut String) {
    match d {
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
                    let id = defs.id(&path);
                    let k = size / upem;
                    let tf = Affine([k * scale, 0.0, 0.0, k, x + pen * size * scale, *y]);
                    let _ = write!(out, "<use xlink:href=\"#{id}\" transform=\"{}\"/>", mat(tf));
                }
                pen += adv;
            }
            out.push_str("</g>");
        }
        Draw::Math { x, y, size, lbox, color } => {
            let k = *size / 1000.0;
            let base = Affine([k, 0.0, 0.0, k, *x, *y]);
            let c = rgb(*color);
            let _ = write!(out, "<g fill=\"{c}\" stroke=\"{c}\">");
            lbox.paint(&mut |p| match p {
                Paint::Rule(a, w, h) => {
                    let _ = write!(out, "<rect width=\"{}\" height=\"{}\" stroke=\"none\" transform=\"{}\"/>", num(w), num(h), mat(a.then(base)));
                }
                Paint::Glyph(a, g) => {
                    for it in &g.items {
                        let tf = mat(it.tf.then(a).then(base));
                        match &it.shape {
                            Shape::Font(p) => fill(out, defs, p, it.bold, &tf),
                            Shape::Outline(p) => fill(out, defs, p, it.bold, &tf),
                            Shape::Stroke(p) => {
                                let id = defs.id(p);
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
        }
    }
}

fn fill(out: &mut String, defs: &mut Defs, path: &str, bold: bool, tf: &str) {
    let id = defs.id(path);
    if bold {
        let _ = write!(out, "<use xlink:href=\"#{id}\" transform=\"{tf}\" stroke-width=\"30\" stroke-linejoin=\"round\"/>");
    } else {
        let _ = write!(out, "<use xlink:href=\"#{id}\" transform=\"{tf}\" stroke=\"none\"/>");
    }
}
