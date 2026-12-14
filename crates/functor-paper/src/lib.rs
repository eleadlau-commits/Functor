pub use functor_math::{deform, diag, glyph, lint, math, stdlib, symbols, trace};
pub mod ast;
pub mod doc;
pub mod incr;
pub mod inline;
pub mod json;
pub mod linebreak;
pub mod page;
pub mod pdf;
pub mod reference;
pub mod render;
pub mod svg;
pub mod text;

use diag::{Diagnostic, Diagnostics, Severity};
use glyph::CacheStats;
use trace::Trace;

pub struct Output {
    pub html: String,
    pub diagnostics: Vec<Diagnostic>,
    pub stats: CacheStats,
    pub traces: Vec<Trace>,
}

impl Output {
    pub fn errors(&self) -> usize {
        self.diagnostics.iter().filter(|d| d.severity == Severity::Error).count()
    }

    pub fn to_json(&self) -> String {
        let diags = diags_json(&self.diagnostics);
        let stats = json::Obj::new()
            .num("built", self.stats.built)
            .num("hits", self.stats.hits)
            .num("fromFont", self.stats.from_font)
            .end();
        let traces = json::array(self.traces.iter().map(trace_json));
        json::Obj::new().str("html", &self.html).raw("diagnostics", diags).raw("stats", stats).raw("traces", traces).end()
    }
}

pub fn diags_json(diagnostics: &[Diagnostic]) -> String {
    json::array(diagnostics.iter().map(|d| {
        json::Obj::new()
            .str("severity", d.severity.as_str())
            .num("line", d.line)
            .num("col", d.col)
            .str("message", &d.message)
            .raw("hint", json::opt(d.hint.as_deref()))
            .end()
    }))
}

pub fn trace_json(t: &Trace) -> String {
    let strs = |v: &[String]| json::array(v.iter().map(|s| json::string(s)));
    let ops = json::array(t.ops.iter().map(|o| json::Obj::new().str("name", o).str("meaning", trace::op_meaning(o)).end()));
    json::Obj::new()
        .num("line", t.line)
        .num("col", t.col)
        .num("endLine", t.end_line)
        .num("endCol", t.end_col)
        .str("source", &t.source)
        .str("form", t.form.as_str())
        .str("meaning", &t.meaning)
        .raw("style", strs(&t.style))
        .raw("hand", strs(&t.hand))
        .str("recipe", &t.recipe)
        .raw("ops", ops)
        .str("glyph", &t.glyph.text())
        .end()
}

fn traced<T>(env: &math::MathEnv, diags: &mut Diagnostics, f: impl FnOnce(&mut Diagnostics) -> T) -> (T, Vec<Trace>) {
    trace::start();
    let out = f(diags);
    let traces = trace::finish();
    lint::lint(&traces.iter().collect::<Vec<_>>(), env, diags);
    (out, traces)
}

pub fn compile(src: &str) -> Output {
    compile_width(src, None)
}

pub fn compile_width(src: &str, width_pt: Option<f64>) -> Output {
    glyph::take_stats();
    let mut diags = Diagnostics::default();
    let d = doc::parse(src, &mut diags);
    let (html, traces) = traced(&d.env, &mut diags, |diags| render::render_width(&d, diags, width_pt));
    Output { html, diagnostics: diags.finish(), stats: glyph::take_stats(), traces }
}

pub struct PdfOutput {
    pub pdf: Vec<u8>,
    pub diagnostics: Vec<Diagnostic>,
    pub pages: usize,
}

pub fn compile_pdf(src: &str) -> PdfOutput {
    let mut diags = Diagnostics::default();
    let d = doc::parse(src, &mut diags);
    let (layout, _) = traced(&d.env, &mut diags, |diags| page::layout(&d, diags));
    let pages = layout.pages.len();
    PdfOutput { pdf: pdf::write(&layout), diagnostics: diags.finish(), pages }
}

fn layout_doc(src: &str) -> (page::Layout, Vec<Diagnostic>) {
    let mut diags = Diagnostics::default();
    let d = doc::parse(src, &mut diags);
    let (layout, _) = traced(&d.env, &mut diags, |diags| page::layout(&d, diags));
    (layout, diags.finish())
}

fn layout_cached(src: &str, cache: &mut page::LayoutCache) -> (page::Layout, Vec<Diagnostic>) {
    let mut diags = Diagnostics::default();
    let d = doc::parse(src, &mut diags);
    let layout = page::layout_with(&d, &mut diags, Some(cache));
    (layout, diags.finish())
}

pub fn compile_pages(src: &str) -> String {
    let (layout, diags) = layout_doc(src);
    let pages = json::array(svg::pages(&layout).iter().map(|p| json::string(p)));
    json::Obj::new().num("width", layout.width).num("height", layout.height).raw("pages", pages).raw("diagnostics", diags_json(&diags)).end()
}

#[derive(Default)]
pub struct PageSession {
    cache: page::LayoutCache,
    size: (f64, f64),
    sent: Vec<(page::Page, u64)>,
    next: u64,
}

impl PageSession {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.sent.clear();
    }

    pub fn compile(&mut self, src: &str) -> String {
        let (mut layout, diags) = layout_cached(src, &mut self.cache);
        if self.size != (layout.width, layout.height) {
            self.sent.clear();
            self.size = (layout.width, layout.height);
        }
        let pages = std::mem::take(&mut layout.pages);
        let mut old = std::mem::take(&mut self.sent).into_iter();
        let mut items = Vec::with_capacity(pages.len());
        for (i, p) in pages.into_iter().enumerate() {
            match old.next() {
                Some((was, key)) if was.draws == p.draws => {
                    items.push(json::Obj::new().num("key", key).end());
                    self.sent.push((p, key));
                }
                _ => {
                    self.next += 1;
                    let svg = svg::page(&layout, &p.draws, i);
                    items.push(json::Obj::new().num("key", self.next).str("svg", &svg).end());
                    self.sent.push((p, self.next));
                }
            }
        }
        json::Obj::new().num("width", layout.width).num("height", layout.height).raw("pages", json::array(items)).raw("diagnostics", diags_json(&diags)).end()
    }
}

thread_local! {
    static EDIT_ENV: std::cell::RefCell<(u64, Option<math::MathEnv>)> = const { std::cell::RefCell::new((0, None)) };
}

fn env_for(doc_src: &str) -> math::MathEnv {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(doc_src, &mut h);
    let key = std::hash::Hasher::finish(&h);
    EDIT_ENV.with(|c| {
        let mut c = c.borrow_mut();
        if c.0 != key || c.1.is_none() {
            let mut diags = Diagnostics::default();
            *c = (key, Some(doc::parse(doc_src, &mut diags).env));
        }
        c.1.clone().unwrap()
    })
}

pub fn math_edit(doc_src: &str, src: &str, display: bool) -> String {
    let env = env_for(doc_src);
    let mut diags = Diagnostics::default();
    let pos = |_: usize| (1, 1);
    let node = {
        let mut ctx = math::Ctx { env: &env, diags: &mut diags, pos: &pos, display };
        math::parse_edit(src, &mut ctx)
    };
    let (svg, marks) = math::render_edit(&node, display);
    let list = json::array(marks.iter().map(|m| {
        json::Obj::new().num("s", m.s as f64).num("e", m.e as f64).raw("hole", if m.hole { "true" } else { "false" }).num("x", m.x).num("y", m.y).num("w", m.w).num("h", m.h).num("b", m.base).num("k", m.k).end()
    }));
    json::Obj::new().str("svg", &svg).raw("marks", list).end()
}

pub fn glyph_svg(recipe: &str) -> Option<String> {
    math::glyph_preview(recipe, &math::MathEnv::new())
}

pub fn symbols_json() -> String {
    let env = math::MathEnv::new();
    let mut all = symbols::all_names();
    all.extend(env.all_types().filter(|t| !symbols::all_names().contains(t)));
    let names = json::array(all.into_iter().map(|n| {
        let kind = if symbols::CALLS.contains(&n) || env.is_type(n) {
            "call"
        } else if symbols::function(n).is_some() {
            "function"
        } else if symbols::greek(n).is_some() {
            "greek"
        } else if symbols::space(n).is_some() {
            "space"
        } else {
            "symbol"
        };
        json::Obj::new().str("name", n).str("kind", kind).end()
    }));
    let ops = json::array(symbols::OPS.iter().map(|o| json::Obj::new().str("name", o.name).str("meaning", o.meaning).end()));
    let later = json::array(symbols::LATER_OPS.iter().map(|(n, _)| json::string(n)));
    let envs = json::array(doc::ENV_KINDS.iter().map(|e| json::string(e)));
    json::Obj::new().raw("names", names).raw("ops", ops).raw("later", later).raw("blocks", envs).end()
}

#[cfg(test)]
mod tests {
    fn formulas(text: &str) -> Vec<(String, bool)> {
        let mut out = Vec::new();
        let mut fence = false;
        let mut block: Option<String> = None;
        for line in text.lines() {
            if line.trim_start().starts_with("```") {
                fence = !fence;
                continue;
            }
            if fence {
                continue;
            }
            if let Some(b) = block.as_mut() {
                if let Some(k) = line.find("$$") {
                    b.push_str(&line[..k]);
                    out.push((block.take().unwrap(), true));
                } else {
                    b.push_str(line);
                    b.push('\n');
                }
                continue;
            }
            if line.trim_start().starts_with("$$") {
                let rest = &line.trim_start()[2..];
                if let Some(k) = rest.find("$$") {
                    out.push((rest[..k].to_string(), true));
                } else {
                    block = Some(rest.to_string());
                }
                continue;
            }
            let mut parts = line.split('`').step_by(2).collect::<Vec<_>>().join(" ");
            parts = parts.replace("\\$", "");
            let bits: Vec<&str> = parts.split('$').collect();
            for k in (1..bits.len().saturating_sub(1)).step_by(2) {
                if !bits[k].trim().is_empty() {
                    out.push((bits[k].to_string(), false));
                }
            }
        }
        out
    }

    fn plain(svg: &str) -> String {
        let a = svg.find("fill=\"currentColor\"").unwrap();
        let b = svg[a..].find('>').unwrap() + a;
        format!("{}{}", &svg[..a], &svg[b..])
    }

    #[test]
    fn edit_render_looks_the_same() {
        let mut files = Vec::new();
        for dir in ["../../docs/reference", "../../docs/reference/math", "../../docs/reference/structures", "../../docs/reference/symbols", "../../docs/reference/document", "../../docs/reference/help", "../../examples", "../../examples/gallery"] {
            if let Ok(rd) = std::fs::read_dir(dir) {
                for e in rd.flatten() {
                    if e.path().extension().is_some_and(|x| x == "fn") {
                        files.push(e.path());
                    }
                }
            }
        }
        let mut n = 0;
        for f in files {
            let text = std::fs::read_to_string(&f).unwrap();
            let mut diags = Diagnostics::default();
            let env = doc::parse(&text, &mut diags).env;
            for (src, display) in formulas(&text) {
                let pos = |_: usize| (1, 1);
                let mut d1 = Diagnostics::default();
                let a = {
                    let mut ctx = math::Ctx { env: &env, diags: &mut d1, pos: &pos, display };
                    math::parse(&src, &mut ctx)
                };
                let mut d2 = Diagnostics::default();
                let b = {
                    let mut ctx = math::Ctx { env: &env, diags: &mut d2, pos: &pos, display };
                    math::parse_edit(&src, &mut ctx)
                };
                let normal = plain(&math::render(&a, display, "x"));
                let (edit, marks) = math::render_edit(&b, display);
                assert_eq!(normal, plain(&edit), "{}: {src}", f.display());
                assert_eq!(d1.finish().len(), d2.finish().len(), "{}: {src}", f.display());
                if !src.trim().is_empty() {
                    assert!(!marks.is_empty(), "{src}");
                }
                n += 1;
            }
        }
        assert!(n > 300, "only {n} formulas");
    }

    use super::*;

    const SAMPLE: &str = "---\nfunctor: 1\ntitle: Test\n---\n\nobject vec: F\nsym csum = sum.circle\nlet n = 3\n\n# Intro {#sec:intro}\n\nWe have $F = m a$ and {n} items, see @eq:main and @sec:intro.\n\n$$\ncsum_(k = 1)^n a_k = 0\n$$ {#eq:main}\n\n::: theorem {#thm:a title=\"Main\"}\nIf $x in.not A$ then @thm:a holds.\n:::\n";

    #[test]
    fn blocks_carry_source_lines() {
        let src = "---\nfunctor: 1\n---\n\n# Intro\n\nOne line\nand two.\n\n::: note\nFirst.\n\n$$\nx = 1\n$$\n:::\n";
        let html = compile(src).html;
        assert!(html.contains("<h2 data-fn-line=\"5\" data-fn-end-line=\"5\""), "{html}");
        assert!(html.contains("<p data-fn-line=\"7\" data-fn-end-line=\"8\""), "{html}");
        assert!(html.contains("data-fn-line=\"10\" data-fn-end-line=\"16\""), "{html}");
        assert!(html.contains("<div data-fn-rel=\"3-5\" class=\"fn-equation\""), "{html}");
    }

    fn fn_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                fn_files(&p, out);
            } else if p.extension().is_some_and(|x| x == "fn") {
                out.push(p);
            }
        }
    }

    fn pages_of(src: &str, cache: Option<&mut page::LayoutCache>) -> Vec<String> {
        let mut diags = Diagnostics::default();
        let d = doc::parse(src, &mut diags);
        svg::pages(&page::layout_with(&d, &mut diags, cache))
    }

    #[test]
    fn cached_layout_matches_full_layout() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files = Vec::new();
        fn_files(&root.join("examples"), &mut files);
        fn_files(&root.join("docs/reference"), &mut files);
        assert!(files.len() > 5);
        for f in files {
            let src = std::fs::read_to_string(&f).unwrap();
            let mut cache = page::LayoutCache::new();
            assert_eq!(pages_of(&src, Some(&mut cache)), pages_of(&src, None), "{}", f.display());
            let lines: Vec<&str> = src.lines().collect();
            let picks: Vec<usize> = (0..lines.len()).filter(|&i| lines[i].chars().next().is_some_and(char::is_alphabetic)).step_by(5).take(3).collect();
            for i in picks {
                for add in [" zz", " a much longer phrase that may wrap onto one more line of the page"] {
                    let mut edited = lines.clone();
                    let line = format!("{}{add}", lines[i]);
                    edited[i] = &line;
                    let text = edited.join("\n");
                    assert_eq!(pages_of(&text, Some(&mut cache)), pages_of(&text, None), "{} line {}", f.display(), i + 1);
                }
            }
            assert_eq!(pages_of(&src, Some(&mut cache)), pages_of(&src, None), "{} back", f.display());
            assert!(cache.reused > 0 || src.lines().count() < 10, "{}", f.display());
        }
    }

    #[test]
    fn page_session_sends_only_changed_pages() {
        let mut src = String::from("---\nfunctor: 1\n---\n\n");
        for i in 0..120 {
            src.push_str(&format!("Paragraph {i} has some words that fill the line and $x_{i}$.\n\n"));
        }
        let mut s = PageSession::new();
        let first = s.compile(&src);
        let total = first.matches("\"svg\"").count();
        assert!(total > 2, "{total}");
        let same = s.compile(&src);
        assert_eq!(same.matches("\"svg\"").count(), 0);
        let edited = src.replacen("Paragraph 0 has", "Paragraph 0 now has", 1);
        assert_eq!(s.compile(&edited).matches("\"svg\"").count(), 1);
        s.reset();
        assert_eq!(s.compile(&edited).matches("\"svg\"").count(), total);
    }

    #[test]
    fn compiles_sample_without_diagnostics() {
        let out = compile(SAMPLE);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        assert!(out.html.contains("Theorem\u{A0}1"));
        assert!(out.html.contains("(1)"));
        assert!(out.html.contains("Section\u{A0}1"));
        assert!(out.to_json().starts_with("{\"html\""));
    }

    #[test]
    fn reports_bad_ref_and_missing_version() {
        let out = compile("See @eq:mian.\n\n$$ x $$ {#eq:main}\n");
        assert_eq!(out.diagnostics.len(), 2, "{:?}", out.diagnostics);
        assert!(out.diagnostics.iter().any(|d| d.hint.as_deref() == Some("Did you mean `@eq:main`?")));
    }

    #[test]
    fn phase_one_features_are_refused_clearly() {
        let out = compile("functor: 1\n\nkind tensor\n\n$x.deform$\n");
        assert!(out.diagnostics.iter().any(|d| d.hint.as_deref() == Some("Write `type tensor`.")), "{:?}", out.diagnostics);
    }

    #[test]
    fn standard_package_loads_by_default() {
        let out = compile("---\nfunctor: 1\n---\n\n$Th(S) = Gen(G, R) / approx_S$ and $ord(g)$\n");
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        let out = compile("---\nfunctor: 1\n---\n\nuse logic\n");
        assert!(out.diagnostics.iter().any(|d| d.message.contains("not necessary")), "{:?}", out.diagnostics);
        let out = compile("---\nfunctor: 1\n---\n\nuse logik\n");
        assert!(out.diagnostics.iter().any(|d| d.hint.as_deref() == Some("Did you mean `logic`?")), "{:?}", out.diagnostics);
    }

    #[test]
    fn own_types() {
        let src = "---\nfunctor: 1\n---\n\ntype frame\nset frame(style: frak)\nobject frame: F, G\n\n$F + G + frame.(H)$ and $F.frak.frak$\n";
        let out = compile(src);
        let plain = compile("---\nfunctor: 1\n---\n\n$F.frak + G.frak + H.frak$ and $F.frak.frak$\n");
        assert!(out.diagnostics.iter().any(|d| d.message.contains("type `frame`")), "{:?}", out.diagnostics);
        assert_eq!(out.html.matches("<svg").count(), plain.html.matches("<svg").count());
        let bad = compile("---\nfunctor: 1\n---\n\ntype fr\ntype ring = matrix\nobject grp: K\nset frame(style: frak)\ntype frame\nset frame(style: hat)\n");
        let msgs: Vec<&str> = bad.diagnostics.iter().map(|d| d.message.as_str()).collect();
        for want in ["`fr` is a built-in call, so it cannot be a type.", "A type line has a name and, at the end, its meaning in quotes.", "Unknown type `grp`.", "`set frame` is not known.", "`hat` is not a style."] {
            assert!(msgs.contains(&want), "missing {want}: {msgs:?}");
        }
        let vec = compile("---\nfunctor: 1\n---\n\ntype vec \"вектор\"\nset vec(style: bold)\nobject vec: v\ntype w\nobject w: a\n\n$v + cv.(1, 2) + w.(b) + w(t) + a$\n");
        assert!(vec.diagnostics.is_empty(), "{:?}", vec.diagnostics);
    }

    #[test]
    fn unnumbered_block_kinds() {
        let src = "---\nfunctor: 1\n---\n\nset remark(numbering: none)\n\n::: theorem {#thm:a}\nA.\n:::\n\n::: remark {#rem:r title=\"Why\"}\nR.\n:::\n\n::: lemma {numbering=none}\nL.\n:::\n\n::: proposition {#prop:p}\nP.\n:::\n\n::: remark {numbering=on #rem:n}\nN.\n:::\n\nSee @thm:a, @rem:r, @prop:p, @rem:n.\n";
        let out = compile(src);
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        for s in [">Theorem 1<", ">Remark<", ">Lemma<", ">Proposition 2<", ">Remark 3<", ">Why</a>", ">Proposition\u{A0}2</a>", ">Remark\u{A0}3</a>"] {
            assert!(out.html.contains(s), "missing {s}");
        }
        let warn = compile("---\nfunctor: 1\n---\n\nset example(numbering: none)\n\n::: example {#ex:a}\nE.\n:::\n\n@ex:a\n");
        assert_eq!(warn.errors(), 0);
        assert!(warn.diagnostics.iter().any(|d| d.message.contains("no number and no title")));
        let bad = compile("---\nfunctor: 1\n---\n\nset remark(numbering: off)\nset note(numbering: none)\n");
        assert_eq!(bad.errors(), 2, "{:?}", bad.diagnostics);
    }

    #[test]
    fn set_rules_for_structures() {
        let ok = compile("---\nfunctor: 1\n---\n\nsym lsf = L.script\nset cv(fence: angle, grow: magnify)\nset mat(fence: brack)\nset cs(word: \"if\")\nset norm(fence: lsf)\n\n$cv.(1, 2) + mat.(1; 2) + norm.(x) + cs.(1, x gt 0)$\n");
        assert!(ok.diagnostics.is_empty(), "{:?}", ok.diagnostics);
        let bad = compile("---\nfunctor: 1\n---\n\nset abs(fence: nope.x)\nset vec(fence: angle)\nset wrap(grow: big)\nset vec(style: column)\n");
        assert_eq!(bad.errors(), 4, "{:?}", bad.diagnostics);
        assert!(bad.diagnostics.iter().any(|d| d.hint.as_deref() == Some("A type has only `style`. For a column of entries, write `set cv(fence: ...)`.")));
    }

    #[test]
    fn set_rules_for_arrow_kinds_and_greek() {
        let ok = compile("---\nfunctor: 1\n---\n\nset mono(style: hook)\nset epi(style: plain)\nset greek(phi: alt, pi: up)\n\n$f: A mono B$, $phi + pi + yo(A)$\n");
        assert!(ok.diagnostics.is_empty(), "{:?}", ok.diagnostics);
        let bad = compile("---\nfunctor: 1\n---\n\nset mono(style: hooks)\nset greek(alpha: alt)\nset greek(phi: script)\nset greek(phy: alt)\n");
        assert_eq!(bad.errors(), 4, "{:?}", bad.diagnostics);
        assert!(bad.diagnostics.iter().any(|d| d.hint.as_deref() == Some("Did you mean `hook`?")));
        assert!(bad.diagnostics.iter().any(|d| d.message == "`alpha` has no other common form."));
        assert!(bad.diagnostics.iter().any(|d| d.hint.as_deref() == Some("Did you mean `phi`?")));
    }

    #[test]
    fn set_rules_for_symbol_names() {
        let paths = |src: &str| -> Vec<String> {
            let html = compile(&format!("---\nfunctor: 1\n---\n\n{src}\n")).html;
            html.split(" d=\"").skip(1).map(|p| p.split('"').next().unwrap_or("").to_string()).collect()
        };
        assert_eq!(paths("set le(style: alt)\n\n$a le b$"), paths("$a le.alt b$"));
        assert_eq!(paths("set partial(style: slant)\n\n$partial f$"), paths("$partial.slant f$"));
        assert_eq!(paths("set implies(style: wide)\n\n$A implies B$"), paths("$A implies.wide B$"));
        assert_eq!(paths("set implies(style: wide)\n\n$A implies.wide B$"), paths("$A implies.wide B$"));
        assert_ne!(paths("$a le.alt.not b$"), paths("$a le.not b$"));
        let ok = compile("---\nfunctor: 1\n---\n\nset le(style: alt)\nset integral(limits: over)\nset lim(limits: side)\nset limits(overhang: off)\n\n$a le.not b + integral_0^1 f + lim_(n to infty) a_n$\n");
        assert!(ok.diagnostics.is_empty(), "{:?}", ok.diagnostics);
        let bad = compile("---\nfunctor: 1\n---\n\nset le(style: hat)\nset emptyset(style: alt)\nset sum(limits: under)\nset sin(limits: over)\nset lee(style: alt)\nset limits(overhang: maybe)\nset eq(limits: side)\n");
        assert_eq!(bad.errors(), 7, "{:?}", bad.diagnostics);
        assert!(bad.diagnostics.iter().any(|d| d.message == "`hat` changes what `le` means, so a style rule cannot give it."));
        assert!(bad.diagnostics.iter().any(|d| d.message == "`emptyset` has no other common form."));
        assert!(bad.diagnostics.iter().any(|d| d.hint.as_deref() == Some("Did you mean `le`?")));
    }

    #[test]
    fn overhang_rule_keeps_limits_inside_the_operator_box() {
        let src = "$$\nx + sum_(i = 1, j lt i, k lt j)^n y\n$$\n";
        let width = |rule: &str| -> f64 {
            let html = compile(&format!("---\nfunctor: 1\n---\n\n{rule}{src}")).html;
            let vb = html.rsplit("viewBox=\"").next().unwrap_or("").split('"').next().unwrap_or("").to_string();
            vb.split(' ').nth(2).and_then(|w| w.parse().ok()).unwrap_or(0.0)
        };
        assert!(width("set limits(overhang: off)\n\n") > width("") + 500.0);
    }

    #[test]
    fn page_break_rules() {
        let out = compile("---\nfunctor: 1\n---\n\nset heading(new_page: 1)\n\n# One\n\nText.\n\n# Two\n\nText.\n\n===\n\n## Three\n");
        assert!(out.diagnostics.iter().all(|d| d.severity != crate::diag::Severity::Error));
        assert_eq!(out.html.matches("fn-new-page").count(), 1);
        assert_eq!(out.html.matches("fn-page-break").count(), 1);
        let bad = compile("---\nfunctor: 1\n---\n\nset heading(new_page: 7)\n\nTitle\n===\n\n::: note\n===\n:::\n");
        let msgs: Vec<&str> = bad.diagnostics.iter().map(|d| d.message.as_str()).collect();
        assert!(msgs.iter().any(|m| m.contains("not a heading level")), "{msgs:?}");
        assert!(msgs.iter().any(|m| m.contains("does not make the line above a heading")), "{msgs:?}");
        assert!(msgs.iter().any(|m| m.contains("cannot go in a block")), "{msgs:?}");
    }

    #[test]
    fn document_style_rules() {
        let quiet = compile("---\nfunctor: 1\n---\n\nText.\n");
        assert!(quiet.html.contains("fn-doc fn-style-quiet"));
        let classic = compile("---\nfunctor: 1\n---\n\nset document(style: classic, accent: #7091AC)\n\nText.\n");
        assert!(classic.diagnostics.is_empty(), "{:?}", classic.diagnostics);
        assert!(classic.html.contains("fn-doc fn-style-classic"));
        assert!(classic.html.contains("--fn-accent:#7091AC"));
        let bad = compile("---\nfunctor: 1\n---\n\nset document(style: quite, accent: blue)\n");
        assert_eq!(bad.errors(), 2, "{:?}", bad.diagnostics);
        assert!(bad.diagnostics.iter().any(|d| d.hint.as_deref() == Some("Did you mean `quiet`?")));
    }

    #[test]
    fn svg_pages_match_pdf() {
        let src = "---\nfunctor: 1\ntitle: T\n---\n\nset heading(new_page: 1)\n\n# One\n\nText $sum_(n=1)^infty a_n$ and $rt.(x)$.\n\n# Two\n\nMore.\n\n===\n\nLast.\n";
        let out = compile_pages(src);
        let pdf = compile_pdf(src);
        assert_eq!(out.matches("<svg class=\\\"fn-page\\\"").count(), pdf.pages);
        assert!(out.contains("data-fn-line=\\\"10\\\" data-fn-end-line=\\\"10\\\""));
        assert!(out.contains("aria-label=\\\"rt.(x)\\\""));
        assert!(out.contains(">More.</text>"));
        assert_eq!(pdf.pages, 3);
        assert!(out.contains("\"diagnostics\":[]"));
        assert!(out.contains("xlink:href=\\\"#fp0-"));
        assert!(out.contains(">Last.</text>"));
        assert!(!out.contains("fill=\\\"transparent\\\" font-family"));
    }

    #[test]
    fn margin_notes() {
        let src = "---\nfunctor: 1\n---\n\nText with a note.^[A note with $x^2$ and [a link](https://example.org).] More text.^[Second.]\n";
        let quiet = compile(src);
        assert!(quiet.diagnostics.is_empty(), "{:?}", quiet.diagnostics);
        assert!(quiet.html.contains("fn-has-notes"));
        assert_eq!(quiet.html.matches("class=\"fn-mark\"").count(), 2);
        assert_eq!(quiet.html.matches("class=\"fn-side\"").count(), 2);
        assert!(quiet.html.contains("<span class=\"fn-side-n\">2</span>"));
        let classic = compile(&src.replace("---\n\nText", "---\n\nset document(style: classic)\n\nText"));
        assert!(classic.html.contains("fn-style-classic fn-has-notes"));
        let open = compile("---\nfunctor: 1\n---\n\nA note ^[never closed.\n");
        assert_eq!(open.errors(), 1, "{:?}", open.diagnostics);
        let plain = compile("---\nfunctor: 1\n---\n\nNo notes, and \\^[ is plain.\n");
        assert!(!plain.html.contains("fn-has-notes") && plain.html.contains("^["));
        assert!(compile_pdf(src).diagnostics.is_empty());
    }

    #[test]
    fn trace_shows_four_layers() {
        let out = compile("---\nfunctor: 1\n---\n\nobject vec: v\nsym csum = sum.circle\n\n$v + norm.(v) + csum + theta.hat$\n");
        assert!(out.diagnostics.is_empty(), "{:?}", out.diagnostics);
        let at = |src: &str| out.traces.iter().find(|t| t.source == src).unwrap_or_else(|| panic!("no trace for {src}: {:?}", out.traces));
        let v = at("v");
        assert_eq!((v.line, v.col, v.form), (8, 2, trace::Form::Object));
        assert_eq!(v.recipe, "v.arrow");
        assert!(v.style[0].contains("set vec(style: arrow)"));
        let n = at("norm.(v)");
        assert_eq!((n.form, n.recipe.as_str()), (trace::Form::Kind, "fence: vbar.x2"));
        let c = at("csum");
        assert_eq!((c.form, c.recipe.as_str()), (trace::Form::Sym, "sum.circle"));
        let h = at("theta.hat");
        assert_eq!(h.ops[0], "hat");
        assert_eq!(h.glyph, trace::Source::Built);
        assert!(out.to_json().contains("\"traces\":[{"));
    }

    #[test]
    fn notation_check() {
        let src = "---\nfunctor: 1\n---\n\nobject vec: v\nsym csum = sum.circle\n\n$norm.(v) + (w).vbar.x2 + abs.(x) + (y).vbar + v.bold + v.arrow + u.arrow + u.bold + csum + sum.circle$\n";
        let out = compile(src);
        let hints: Vec<&str> = out.diagnostics.iter().filter_map(|d| d.hint.as_deref()).collect();
        for want in ["Write `norm.(w)`.", "Write `abs.(y)`.", "Remove `.bold`, or change the rule for the whole type: `set vec(style: bold)`.", "Remove `.arrow`.", "Write `csum`."] {
            assert!(hints.contains(&want), "missing {want}: {:?}", out.diagnostics);
        }
        assert!(out.diagnostics.iter().any(|d| d.message.starts_with("`u` has two vector looks")));
        assert!(out.diagnostics.iter().all(|d| d.severity == Severity::Warning));
        assert_eq!(out.diagnostics.len(), 6, "{:?}", out.diagnostics);
        let off = compile(&src.replace("sym csum", "set lint(notation: off)\nsym csum"));
        assert!(off.diagnostics.is_empty(), "{:?}", off.diagnostics);
        let two = compile("---\nfunctor: 1\n---\n\nset abs(fence: vbar.x2)\n\n$abs.(x) + norm.(v)$\n");
        assert!(two.diagnostics.iter().any(|d| d.message.contains("different meanings")), "{:?}", two.diagnostics);
        let bad = compile("---\nfunctor: 1\n---\n\nset lint(notation: maybe)\n");
        assert_eq!(bad.errors(), 1);
    }

    #[test]
    fn style_presets() {
        let src = "---\nfunctor: 1\ntitle: T\nauthor: A\n---\n\nset document(style: STYLE)\n\n# One\n\nText.^[A note.] More.^[Close.]\n\n::: theorem {title=\"X\"}\nBody.\n:::\n\n- An item.^[In a list.]\n";
        for st in ["quiet", "classic", "lecture", "compact", "board"] {
            let doc = src.replace("STYLE", st);
            let out = compile(&doc);
            assert!(out.diagnostics.is_empty(), "{st}: {:?}", out.diagnostics);
            assert!(out.html.contains(&format!("fn-style-{st}")));
            let pdf = compile_pdf(&doc);
            assert!(pdf.diagnostics.is_empty() && pdf.pages >= 1, "{st}");
        }
        let compact = compile(&src.replace("STYLE", "compact"));
        assert!(compact.html.contains("fn-cols-2"));
        let narrow = compile_width(&src.replace("STYLE", "compact"), Some(300.0));
        assert!(!narrow.html.contains("fn-cols-2"));
        let board = compile(&src.replace("STYLE", "board"));
        assert!(board.html.contains("--fn-text-size:13.2pt"));
        let lecture = compile(&src.replace("STYLE", "lecture"));
        assert!(lecture.html.contains("fn-headed"));
    }

    #[test]
    fn compact_indents_paragraphs() {
        let src = "---\nfunctor: 1\n---\n\nset document(style: STYLE)\n\n# One\n\nAlpha text.\n\nBravo text.\n\n::: theorem\nCharlie text.\n\nDelta text.\n:::\n\nEcho text.\n\n- Foxtrot.\n- Golf.\n\nHotel text.\n";
        let compact = compile(&src.replace("STYLE", "compact"));
        assert!(compact.diagnostics.is_empty(), "{:?}", compact.diagnostics);
        assert_eq!(compact.html.matches("fn-par fn-indented").count(), 2);
        assert_eq!(compact.html.matches("class=\"fn-indent\"").count(), 2);
        for st in ["quiet", "classic", "lecture", "board"] {
            let out = compile(&src.replace("STYLE", st));
            assert!(!out.html.contains("fn-indented"), "{st}");
        }
    }

    #[test]
    fn symbols_list_is_json() {
        let s = symbols_json();
        assert!(s.contains("\"circle\"") && s.contains("\"theorem\""));
    }
}
