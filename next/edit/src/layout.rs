use std::collections::HashMap;

use functor_templates::{respan_row, Bind, Defs, Match};
use functor_units::{Base, Body, Diag, Level, Row, Span, Unit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cont {
    Top,
    Bracket {
        unit: Span,
        empty: bool,
    },
    Slot {
        owner: Span,
        mark: usize,
        grouped: bool,
        end: usize,
    },
    Arg {
        op: Span,
        only_empty: bool,
        whole: bool,
    },
    Text {
        unit: Span,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Leaf,
    Number,
    Open,
    ChainOp(Span),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Before {
    pub span: Span,
    pub kind: Kind,
    pub letter: bool,
    pub number: bool,
    pub has_sub: bool,
    pub has_sup: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stop {
    pub offset: usize,
    pub depth: usize,
    pub cont: Cont,
    pub row: Span,
    pub before: Option<Before>,
    pub next: Option<usize>,
}

pub struct Layout {
    pub stops: Vec<Stop>,
    pub html: String,
}

struct W<'a> {
    src: &'a str,
    diags: &'a [Diag],
    stops: Vec<Stop>,
    html: String,
    want: bool,
    caret: Option<(usize, usize)>,
    sel: Option<(usize, usize, usize)>,
    quiet: bool,
    defs: &'a Defs,
    binds: Vec<HashMap<String, String>>,
    hide_br: bool,
    tpl_depth: usize,
}

pub fn layout(
    src: &str,
    defs: &Defs,
    row: &Row,
    diags: &[Diag],
    want_html: bool,
    caret: Option<(usize, usize)>,
    sel: Option<(usize, usize, usize)>,
) -> Layout {
    let mut w = W {
        src,
        diags,
        stops: Vec::new(),
        html: String::new(),
        want: want_html,
        caret,
        sel,
        quiet: false,
        defs,
        binds: Vec::new(),
        hide_br: false,
        tpl_depth: 0,
    };
    w.row(row, 0, Cont::Top);
    Layout {
        stops: w.stops,
        html: w.html,
    }
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '&' => o.push_str("&amp;"),
            '"' => o.push_str("&quot;"),
            _ => o.push(c),
        }
    }
    o
}

pub fn glyph(name: &str) -> Option<&'static str> {
    Some(match name {
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" => "θ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "omicron" => "ο",
        "pi" => "π",
        "rho" => "ρ",
        "sigma" => "σ",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Xi" => "Ξ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Upsilon" => "Υ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        "sum" => "∑",
        "prod" => "∏",
        "integral" => "∫",
        "infty" => "∞",
        "partial" => "∂",
        "nabla" => "∇",
        "in" => "∈",
        "to" => "→",
        "le" => "≤",
        "ge" => "≥",
        "eq" => "=",
        "lt" => "<",
        "gt" => ">",
        "arrow" => "→",
        "cdot" => "·",
        "times" => "×",
        "plus" => "+",
        "minus" => "−",
        "implies" => "⇒",
        "iff" => "⇔",
        "forall" => "∀",
        "exists" => "∃",
        "hat" => "ˆ",
        "bar" => "¯",
        "dot" => "˙",
        "tilde" => "˜",
        "slash" => "/",
        "square" => "□",
        "circle" => "○",
        "radical" => "√",
        "lparen" => "(",
        "rparen" => ")",
        "lbrace" => "{",
        "rbrace" => "}",
        "lbracket" => "[",
        "rbracket" => "]",
        _ => return None,
    })
}

impl<'a> W<'a> {
    fn push(&mut self, s: Stop) -> usize {
        if self.quiet {
            return usize::MAX;
        }
        if let Some(l) = self.stops.last() {
            if l.offset == s.offset && l.depth == s.depth {
                return self.stops.len() - 1;
            }
        }
        self.stops.push(s);
        let k = self.stops.len() - 1;
        if self.want {
            let on = self.caret == Some((s.offset, s.depth));
            let gap = s.before.is_some()
                && s.next.is_none()
                && !matches!(s.cont, Cont::Text { .. })
                && self.src.as_bytes().get(s.offset) == Some(&b' ');
            self.html.push_str(&format!(
                "<i class=\"s{}{}\" data-k=\"{k}\"></i>",
                if on { " on" } else { "" },
                if gap { " gap" } else { "" }
            ));
        }
        k
    }

    fn mark(&self, span: Span) -> &'static str {
        let mut cls = "";
        for d in self.diags {
            let hit = d.span.start < span.end.max(span.start + 1)
                && span.start < d.span.end.max(d.span.start + 1);
            if hit {
                match d.level {
                    Level::Error => return " err",
                    Level::Warning => cls = " warn",
                    Level::Info => {}
                }
            }
        }
        cls
    }

    fn row(&mut self, row: &Row, depth: usize, cont: Cont) {
        if self.want {
            self.html.push_str(if row.units.is_empty() {
                "<span class=\"row em\">"
            } else {
                "<span class=\"row\">"
            });
        }
        let first = self.stops.len();
        let mut before: Option<Before> = None;
        let mut offset = row
            .units
            .first()
            .map(|u| u.span.start)
            .unwrap_or(row.span.start);
        let matches = if self.tpl_depth > 8 {
            Vec::new()
        } else {
            self.defs.match_row(&row.units)
        };
        let mut next_match = matches.into_iter().peekable();
        let mut idx = 0;
        while idx < row.units.len() {
            if next_match.peek().is_some_and(|m| m.start == idx) {
                let m = next_match.next().unwrap();
                self.group(row, &m, depth, cont, &mut before, &mut offset);
                idx = m.end;
                continue;
            }
            let u = &row.units[idx];
            let k = self.push(Stop {
                offset,
                depth,
                cont,
                row: row.span,
                before,
                next: Some(u.span.start),
            });
            self.hide_br = idx > 0 && self.defs.input_bracket(&row.units, idx - 1);
            self.unit(u, depth, k);
            before = Some(before_of(u));
            offset = u.span.end;
            idx += 1;
        }
        self.push(Stop {
            offset: if row.units.is_empty() {
                row.span.start
            } else {
                offset
            },
            depth,
            cont,
            row: row.span,
            before,
            next: None,
        });
        let _ = first;
        if self.want {
            self.html.push_str("</span>");
        }
    }

    fn group(
        &mut self,
        row: &Row,
        m: &Match,
        depth: usize,
        cont: Cont,
        before: &mut Option<Before>,
        offset: &mut usize,
    ) {
        let mut captured: HashMap<String, String> = HashMap::new();
        let mut pending = String::new();
        let mut last: Option<String> = None;
        let mut j = m.start;
        while j < m.end {
            let run = m.binds.iter().find_map(|(n, b)| match *b {
                Bind::Run(s, e) if s == j => Some((n.clone(), e)),
                _ => None,
            });
            if let Some((name, e)) = run {
                let saved = std::mem::take(&mut self.html);
                let defs = self.defs;
                let inner: Vec<_> = if self.tpl_depth > 8 {
                    Vec::new()
                } else {
                    defs.match_row(&row.units[j..e])
                        .iter()
                        .map(|x| x.shifted(j))
                        .collect()
                };
                let mut it = inner.into_iter().peekable();
                let mut i = j;
                while i < e {
                    if it.peek().is_some_and(|x| x.start == i) {
                        let x = it.next().unwrap();
                        self.group(row, &x, depth, cont, before, offset);
                        i = x.end;
                        continue;
                    }
                    let u = &row.units[i];
                    let k = self.push(Stop {
                        offset: *offset,
                        depth,
                        cont,
                        row: row.span,
                        before: *before,
                        next: Some(u.span.start),
                    });
                    self.hide_br = i > j && self.defs.input_bracket(&row.units, i - 1);
                    self.unit(u, depth, k);
                    *before = Some(before_of(u));
                    *offset = u.span.end;
                    i += 1;
                }
                let body = std::mem::replace(&mut self.html, saved);
                captured.insert(name.clone(), format!("{pending}{body}"));
                pending.clear();
                last = Some(name);
                j = e;
                continue;
            }
            let u = &row.units[j];
            let saved = std::mem::take(&mut self.html);
            let k = if m.binds.is_empty() && j > m.start {
                usize::MAX
            } else {
                self.push(Stop {
                    offset: *offset,
                    depth,
                    cont,
                    row: row.span,
                    before: *before,
                    next: Some(u.span.start),
                })
            };
            let marker = std::mem::take(&mut self.html);
            let hole = m.binds.iter().find_map(|(n, b)| match b {
                Bind::Unit(i, drop) if *i == j => Some((n.clone(), *drop)),
                _ => None,
            });
            match hole {
                Some((name, drop)) => {
                    self.hide_br = drop;
                    self.unit(u, depth, k);
                    self.hide_br = false;
                    let body = std::mem::take(&mut self.html);
                    captured.insert(name.clone(), format!("{pending}{marker}{body}"));
                    pending.clear();
                    last = Some(name);
                }
                None => {
                    for (n, b) in &m.binds {
                        if let Bind::Slot(i, which) = b {
                            if *i == j {
                                let h = self.slot_html(u, *which, depth);
                                captured.insert(n.clone(), h);
                            }
                        }
                    }
                    match last.as_ref().and_then(|l| captured.get_mut(l)) {
                        Some(c) => c.push_str(&marker),
                        None => pending.push_str(&marker),
                    }
                }
            }
            self.html = saved;
            *before = Some(before_of(u));
            *offset = u.span.end;
            j += 1;
        }
        let span = Span {
            start: row.units[m.start].span.start,
            end: row.units[m.end - 1].span.end,
        };
        let rhs = respan_row(m.rhs, span);
        if self.want {
            self.html
                .push_str(&format!("<span class=\"tpl\">{pending}"));
        }
        self.binds.push(captured);
        let was = self.quiet;
        self.quiet = true;
        self.tpl_depth += 1;
        self.row(&rhs, depth + 1, cont);
        self.tpl_depth -= 1;
        self.quiet = was;
        self.binds.pop();
        if self.want {
            self.html.push_str("</span>");
        }
    }

    fn slot_html(&mut self, u: &Unit, which: char, depth: usize) -> String {
        let body = if which == '_' { &u.sub } else { &u.sup };
        let Some(b) = body else { return String::new() };
        let (mark, grouped, end) = self.slot_info(u, which);
        let saved = std::mem::take(&mut self.html);
        self.body(
            b,
            depth + 1,
            Cont::Slot {
                owner: u.span,
                mark,
                grouped,
                end,
            },
        );
        std::mem::replace(&mut self.html, saved)
    }

    fn body(&mut self, b: &Body, depth: usize, cont: Cont) {
        match b {
            Body::Row(r) => self.row(r, depth, cont),
            Body::Grid(rows) => {
                let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
                if self.want {
                    self.html.push_str(&format!(
                        "<span class=\"grid\" style=\"grid-template-columns:repeat({cols},auto)\">"
                    ));
                }
                for r in rows {
                    for (i, cell) in r.iter().enumerate() {
                        if self.want {
                            self.html.push_str("<span class=\"cell\">");
                        }
                        self.row(cell, depth, cont);
                        if self.want {
                            self.html.push_str("</span>");
                        }
                        let _ = i;
                    }
                    for _ in r.len()..cols {
                        if self.want {
                            self.html.push_str("<span class=\"cell\"></span>");
                        }
                    }
                }
                if self.want {
                    self.html.push_str("</span>");
                }
            }
        }
    }

    fn unit(&mut self, u: &Unit, depth: usize, kb: usize) {
        let bound_hole = self.quiet
            && matches!(&u.base, Base::Hole(h) if self.binds.last().is_some_and(|b| b.contains_key(h)));
        let effs = self.defs.effective(u);
        let grid_here = effs.iter().any(|e| e.op.name == "grid") || self.defs.drops_brackets(u);
        let hid_br = std::mem::take(&mut self.hide_br)
            && u.chain.is_empty()
            && !u.has_slots()
            && matches!(
                &u.base,
                Base::Bracket {
                    open: '(',
                    body: Body::Row(_),
                    ..
                }
            );
        let open = self.want;
        if open {
            let gap = if u.glued { "" } else { " gap" };
            let lim = if (u.sub.is_some() || u.sup.is_some()) && self.defs.limits_under(u) {
                " limu"
            } else {
                ""
            };
            self.html.push_str(&format!(
                "<span class=\"u{gap}{lim}{}{}\" data-b=\"{kb}\" data-s=\"{}\" data-e=\"{}\">",
                self.mark(u.span),
                if self
                    .sel
                    .map(|(a, b, d)| d == depth && u.span.start >= a && u.span.end <= b)
                    .unwrap_or(false)
                {
                    " sel"
                } else {
                    ""
                },
                u.span.start,
                u.span.end
            ));
            let big = matches!(
                &u.base,
                Base::Bracket {
                    body: Body::Grid(_),
                    ..
                }
            );
            self.html.push_str(if big {
                "<span class=\"base big\">"
            } else {
                "<span class=\"base\">"
            });
        }
        let base_mark = self.html.len();
        match &u.base {
            Base::Nil => {
                if open {
                    self.html
                        .push_str("<span class=\"nil\" title=\"nil\"></span>");
                }
            }
            Base::Name(n) if n == "rule" => {
                if open {
                    self.html.push_str("<span class=\"rule\"></span>");
                }
            }
            Base::Name(n) => {
                if open {
                    let word = self.defs.type_of(&u.base).is_some_and(|_| {
                        self.defs.effective(u).iter().any(|e| {
                            e.op.name == "alphabet"
                                && e.op.args.as_ref().is_some_and(|a| {
                                    a.first().is_some_and(|r| functor_units::print(r) == "up")
                                })
                        })
                    });
                    let drawn = if word {
                        None
                    } else {
                        functor_glyphs::symbol(n)
                    };
                    match glyph(n) {
                        None if drawn.is_some() => {
                            let g = drawn.unwrap();
                            self.html.push_str(&format!(
                                "<span class=\"gl nm\" title=\"{n}\" style=\"vertical-align:{:.3}em\">{}</span>",
                                -(g.d + 20.0) / 1000.0,
                                functor_glyphs::svg(&g, 1.0)
                            ))
                        }
                        Some(g) => self
                            .html
                            .push_str(&format!("<span class=\"nm\" title=\"{n}\">{g}</span>")),
                        None if n.chars().count() == 1 => self.html.push_str(&format!(
                            "<span class=\"lt\" title=\"{n}\">{}</span>",
                            esc(n)
                        )),
                        None => self.html.push_str(&format!(
                            "<span class=\"nm up\" title=\"{n}\">{}</span>",
                            esc(n)
                        )),
                    }
                }
            }
            Base::Letter(c) => {
                if open {
                    self.html.push_str(&format!(
                        "<span class=\"lt\">{}</span>",
                        esc(&c.to_string())
                    ));
                }
            }
            Base::Number(n) => {
                if open {
                    self.html
                        .push_str(&format!("<span class=\"num\">{n}</span>"));
                }
            }
            Base::Sign(c) => {
                if open {
                    let s = match c {
                        '-' => "−".to_string(),
                        '*' => "∗".to_string(),
                        c => esc(&c.to_string()),
                    };
                    self.html
                        .push_str(&format!("<span class=\"sg\">{s}</span>"));
                }
            }
            Base::Word(wd) => {
                if open {
                    self.html
                        .push_str(&format!("<span class=\"wd\">{}</span>", esc(wd)));
                }
            }
            Base::Hole(h) if self.quiet && self.binds.last().is_some_and(|b| b.contains_key(h)) => {
                if open {
                    let got = self.binds.last_mut().unwrap().get_mut(h).unwrap();
                    let html = std::mem::replace(got, strip_stops(got));
                    self.html.push_str(&html);
                }
            }
            Base::Hole(h) => {
                if open {
                    self.html.push_str(&format!(
                        "<span class=\"hole\" title=\"?{0}\"><span>{0}</span></span>",
                        esc(h)
                    ));
                }
            }
            Base::Text(t) => {
                if open {
                    self.html.push_str("<span class=\"tx\">");
                }
                let inner = u.span.start + 1;
                let cont = Cont::Text { unit: u.span };
                let row = Span {
                    start: inner,
                    end: inner + t.len(),
                };
                let mut at = inner;
                self.push(Stop {
                    offset: at,
                    depth: depth + 1,
                    cont,
                    row,
                    before: None,
                    next: None,
                });
                for ch in t.chars() {
                    if open {
                        let on = self
                            .sel
                            .map(|(a, b, d)| d == depth + 1 && at >= a && at + ch.len_utf8() <= b)
                            .unwrap_or(false);
                        self.html.push_str(&format!(
                            "<span class=\"ch{}\">{}</span>",
                            if on { " sel" } else { "" },
                            if ch == ' ' {
                                "&nbsp;".into()
                            } else {
                                esc(&ch.to_string())
                            }
                        ));
                    }
                    at += ch.len_utf8();
                    self.push(Stop {
                        offset: at,
                        depth: depth + 1,
                        cont,
                        row,
                        before: None,
                        next: None,
                    });
                }
                if open {
                    self.html.push_str("</span>");
                }
            }
            Base::Bracket {
                open: o,
                close: c,
                body,
            } => {
                let hid = if hid_br || grid_here { " hid" } else { "" };
                if open {
                    self.html.push_str(&format!(
                        "<span class=\"br{hid}\">{}</span>",
                        esc(&o.to_string())
                    ));
                }
                let empty = match body {
                    Body::Row(r) => r.units.is_empty(),
                    Body::Grid(g) => g.iter().flatten().all(|r| r.units.is_empty()),
                };
                self.body(
                    body,
                    depth + 1,
                    Cont::Bracket {
                        unit: u.span,
                        empty,
                    },
                );
                if open {
                    self.html.push_str(&format!(
                        "<span class=\"br{hid}\">{}</span>",
                        esc(&c.to_string())
                    ));
                }
            }
        }
        let eff_unit = Unit {
            base: self
                .defs
                .rebase(u)
                .cloned()
                .unwrap_or_else(|| u.base.clone()),
            chain: effs.iter().map(|e| e.op.clone()).collect(),
            ..u.clone()
        };
        let mut drawn = 0;
        let mut glyph_err = None;
        if eff_unit
            .chain
            .first()
            .is_some_and(|o| functor_glyphs::is_glyph_op(&o.name))
        {
            match functor_glyphs::build(&eff_unit) {
                Ok(Some(b)) => {
                    drawn = b.used;
                    if open {
                        self.html.truncate(base_mark);
                        self.html.push_str(&format!(
                            "<span class=\"gl\" style=\"vertical-align:{:.3}em\">{}</span>",
                            -(b.glyph.d + 20.0) / 1000.0,
                            functor_glyphs::svg(&b.glyph, 1.0)
                        ));
                    }
                }
                Ok(None) => {}
                Err(e) => glyph_err = Some(e),
            }
        }
        for (k, eff) in effs.iter().enumerate() {
            let op = &eff.op;
            let cur = if open {
                self.html.split_off(base_mark)
            } else {
                String::new()
            };
            let mut parts: Vec<String> = Vec::new();
            if let Some(args) = &op.args {
                let only_empty = args.iter().all(|a| a.units.is_empty());
                for (i, a) in args.iter().enumerate() {
                    let saved = std::mem::take(&mut self.html);
                    let was = self.quiet;
                    if k < drawn
                        || value_arg(&op.name, i).is_some()
                        || !eff.from_source.get(i).copied().unwrap_or(true)
                    {
                        self.quiet = true;
                    }
                    self.row(
                        a,
                        depth + 1,
                        Cont::Arg {
                            op: op.span,
                            only_empty,
                            whole: op.name == "attach" && i == 1,
                        },
                    );
                    self.quiet = was;
                    parts.push(std::mem::replace(&mut self.html, saved));
                }
            }
            if !open {
                continue;
            }
            let name = esc(&op.name);
            let word = |i: usize| -> Option<String> {
                let r = op.args.as_ref()?.get(i)?;
                if r.units.len() != 1 {
                    return None;
                }
                match &r.units[0].base {
                    functor_units::Base::Word(w) | functor_units::Base::Name(w) => Some(w.clone()),
                    functor_units::Base::Letter(c) => Some(c.to_string()),
                    _ => None,
                }
            };
            let tag = |i: usize, parts: &Vec<String>| -> String {
                let fam = value_arg(&op.name, i).unwrap_or("");
                parts
                    .get(i)
                    .map(|p| {
                        format!(
                            "<span class=\"tag\" data-op=\"{}\" data-arg=\"{i}\" data-fam=\"{fam}\">{p}</span>",
                            op.span.start
                        )
                    })
                    .unwrap_or_default()
            };
            let html = match op.name.as_str() {
                "attach" if parts.len() >= 2 => {
                    let anchor = word(0).unwrap_or_default();
                    let cell = match anchor.as_str() {
                        "top" | "over" => "t",
                        "bottom" | "under" => "b",
                        "sup" => "tr",
                        "sub" => "br",
                        "presup" => "tl",
                        "presub" => "bl",
                        "left" => "l",
                        "right" | "next" => "r",
                        "center" | "around" | "mid" => "c",
                        _ => "x",
                    };
                    let extra: String = (2..parts.len()).map(|i| tag(i, &parts)).collect();
                    let mut parts = parts;
                    if cell == "l" {
                        parts[1] = parts[1].replace(
                            "<span class=\"nm\" title=\"radical\">√</span>",
                            "<span class=\"radsign\" title=\"radical\"><svg viewBox=\"0 0 10 30\" preserveAspectRatio=\"none\"><path d=\"M0.5 18 L3 16 L6.5 29 L10 0.75\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.5\" vector-effect=\"non-scaling-stroke\"/></svg></span>",
                        );
                    }
                    let rad = if cell == "l" && parts[1].contains("class=\"radsign\"") { " rad" } else { "" };
                    format!(
                        "<span class=\"att{rad}\"><span class=\"core\">{cur}</span><span class=\"pl {cell}\">{}{}{extra}</span></span>",
                        tag(0, &parts),
                        parts[1]
                    )
                }
                "group" => {
                    let extra: String = (0..parts.len()).map(|i| tag(i, &parts)).collect();
                    format!("<span class=\"grp\">{cur}{extra}</span>")
                }
                "role" => format!(
                    "<span class=\"role r-{}\">{cur}<span class=\"rtag\" data-op=\"{}\" data-arg=\"0\" data-fam=\"role\">{}</span></span>",
                    word(0).map(|w| esc(&w)).unwrap_or_default(),
                    op.span.start,
                    parts.first().cloned().unwrap_or_default()
                ),
                "connect" => {
                    let grid: &[Vec<Row>] = match &eff_unit.base {
                        Base::Bracket { body: Body::Grid(g), .. } => g,
                        _ => &[],
                    };
                    let cols = grid.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
                    let found = self.defs.arrows(grid, op.args.as_deref().unwrap_or(&[]));
                    let label = |b: &Option<Body>| match b {
                        Some(Body::Row(r)) => esc(&functor_units::print(&functor_units::plain(r)))
                            .replace('"', "&quot;"),
                        _ => String::new(),
                    };
                    let mut spec = Vec::new();
                    let mut errs = Vec::new();
                    for a in &found {
                        match a {
                            Ok(a) => spec.push(format!(
                                "{{&quot;f&quot;:[{},{}],&quot;t&quot;:[{},{}],&quot;k&quot;:&quot;{}&quot;,&quot;a&quot;:&quot;{}&quot;,&quot;b&quot;:&quot;{}&quot;}}",
                                a.from.0, a.from.1, a.to.0, a.to.1, esc(&a.kind), label(&a.above), label(&a.below)
                            )),
                            Err(e) => errs.push(esc(e)),
                        }
                    }
                    let inner: String = parts
                        .iter()
                        .enumerate()
                        .map(|(i, p)| if i == 0 { p.clone() } else { format!("<span class=\"sep\">,</span>{p}") })
                        .collect();
                    let bad = if errs.is_empty() { String::new() } else { format!(" err\" title=\"{}", errs.join(" ")) };
                    format!(
                        "<span class=\"cdg\" data-cols=\"{cols}\" data-arrows=\"[{}]\">{cur}</span><span class=\"op cn{bad}\"><b>arrows</b><span class=\"args\">{inner}</span></span>",
                        spec.join(",")
                    )
                }
                "grid" if parts.is_empty() => cur,
                "grid" => format!("{cur}<span class=\"op\"><b>grid</b>{}</span>", args_html(&parts)),
                g if functor_glyphs::is_glyph_op(g) => {
                    let bad = glyph_err.as_ref().filter(|e| e.op == k);
                    let inner: Vec<String> = parts
                        .iter()
                        .enumerate()
                        .map(|(i, p)| match value_arg(&op.name, i) {
                            Some(fam) => format!(
                                "<span class=\"vtag\" data-op=\"{}\" data-arg=\"{i}\" data-fam=\"{fam}\">{p}</span>",
                                op.span.start
                            ),
                            None => p.clone(),
                        })
                        .collect();
                    format!(
                        "{cur}<span class=\"op gx{}\" title=\"{}\"><b>{name}</b>{}</span>",
                        if bad.is_some() { " err" } else if k < drawn { " gtag" } else { " late" },
                        bad.map(|e| esc(&e.message)).unwrap_or_else(|| if k < drawn {
                            "A glyph operation".into()
                        } else {
                            "A glyph operation after a placement: put it first to draw it".into()
                        }),
                        args_html(&inner)
                    )
                }
                _ => {
                    let why = match self.defs.get(&name) {
                        Some(t) => format!("`.{name}` takes {} input(s)", t.params.len()),
                        None => format!("No template or primitive is named `{name}`"),
                    };
                    format!(
                        "{cur}<span class=\"op gx err\" title=\"{}\"><b>{name}</b>{}</span>",
                        esc(&why),
                        args_html(&parts)
                    )
                }
            };
            self.html.push_str(&html);
        }
        if open {
            self.html.push_str("</span>");
        }
        if !bound_hole && (u.sub.is_some() || u.sup.is_some()) {
            if open {
                self.html.push_str("<span class=\"sc\">");
            }
            let mut parts: Vec<(usize, char, &Body)> = Vec::new();
            for (b, which) in [(&u.sub, '_'), (&u.sup, '^')] {
                if let Some(b) = b {
                    let info = self.slot_info(u, which);
                    parts.push((info.0, which, b));
                }
            }
            parts.sort_by_key(|p| p.0);
            let mut sup_html = String::new();
            let mut sub_html = String::new();
            for (_, which, b) in parts {
                let (mark, grouped, end) = self.slot_info(u, which);
                let saved = std::mem::take(&mut self.html);
                self.body(
                    b,
                    depth + 1,
                    Cont::Slot {
                        owner: u.span,
                        mark,
                        grouped,
                        end,
                    },
                );
                let got = std::mem::replace(&mut self.html, saved);
                if which == '^' {
                    sup_html = got;
                } else {
                    sub_html = got;
                }
            }
            if open {
                self.html.push_str(&format!(
                    "<span class=\"sup\">{sup_html}</span><span class=\"sub\">{sub_html}</span>"
                ));
            }
            if open {
                self.html.push_str("</span>");
            }
        }
        if open {
            self.html.push_str("</span>");
        }
    }

    fn slot_info(&self, u: &Unit, which: char) -> (usize, bool, usize) {
        let bytes = self.src.as_bytes();
        let mut i = u.chain.last().map(|o| o.span.end).unwrap_or(base_end(u));
        let mut mark = i;
        let mut grouped = false;
        let mut end = i;
        while i < u.span.end {
            let c = bytes[i] as char;
            if c == '_' || c == '^' {
                let body = if c == '_' { &u.sub } else { &u.sup };
                let bend = body_end(body.as_ref().unwrap(), i + 1, self.src, u.span.end);
                if c == which {
                    mark = i;
                    grouped = bytes.get(i + 1) == Some(&b'(');
                    end = bend;
                }
                i = bend;
            } else {
                i += 1;
            }
        }
        (mark, grouped, end)
    }
}

fn strip_stops(h: &str) -> String {
    let mut out = String::with_capacity(h.len());
    let mut rest = h;
    while let Some(i) = rest.find("<i class=\"s") {
        out.push_str(&rest[..i]);
        match rest[i..].find("</i>") {
            Some(e) => rest = &rest[i + e + 4..],
            None => {
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

fn base_end(u: &Unit) -> usize {
    match &u.base {
        Base::Nil => u.span.start,
        _ => {
            let n = match &u.base {
                Base::Name(n) | Base::Word(n) => n.len(),
                Base::Letter(c) | Base::Sign(c) => c.len_utf8(),
                Base::Number(n) => n.len(),
                Base::Hole(h) => h.len() + 1,
                Base::Text(t) => t.len() + 2,
                _ => 0,
            };
            match &u.base {
                Base::Bracket { body, .. } => bracket_end(body, u),
                _ => u.span.start + n,
            }
        }
    }
}

fn bracket_end(body: &Body, u: &Unit) -> usize {
    let inner = match body {
        Body::Row(r) => r.span.end,
        Body::Grid(g) => g
            .iter()
            .flatten()
            .map(|r| r.span.end)
            .max()
            .unwrap_or(u.span.start + 1),
    };
    (inner + 1).min(u.span.end)
}

fn body_end(b: &Body, after_mark: usize, src: &str, limit: usize) -> usize {
    let bytes = src.as_bytes();
    if bytes.get(after_mark) == Some(&b'(') {
        let mut depth = 0i32;
        let mut i = after_mark;
        while i < limit {
            match bytes[i] {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return i + 1;
                    }
                }
                b'"' => {
                    i += 1;
                    while i < limit && bytes[i] != b'"' {
                        i += 1;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        return limit;
    }
    match b {
        Body::Row(r) if !r.units.is_empty() => r.span.end,
        _ => after_mark,
    }
}

fn glyph_whole(u: &Unit) -> bool {
    u.chain
        .first()
        .is_some_and(|o| functor_glyphs::is_glyph_op(&o.name))
        && matches!(functor_glyphs::build(u), Ok(Some(b)) if b.used == u.chain.len())
}

fn before_of(u: &Unit) -> Before {
    let kind = if u.sub.is_some() || u.sup.is_some() {
        Kind::Open
    } else if glyph_whole(u) {
        Kind::Leaf
    } else if let Some(op) = u.chain.last() {
        let content = op
            .args
            .as_ref()
            .map(|a| (0..a.len()).any(|i| value_arg(&op.name, i).is_none()))
            .unwrap_or(false);
        if content {
            Kind::Open
        } else {
            Kind::ChainOp(op.span)
        }
    } else {
        match &u.base {
            Base::Bracket { .. } | Base::Text(_) => Kind::Open,
            Base::Number(n) if n.len() > 1 => Kind::Number,
            _ => Kind::Leaf,
        }
    };
    Before {
        span: u.span,
        kind,
        letter: matches!(u.base, Base::Letter(_)) && u.chain.is_empty() && !u.has_slots(),
        number: matches!(u.base, Base::Number(_)) && u.chain.is_empty() && !u.has_slots(),
        has_sub: u.sub.is_some(),
        has_sup: u.sup.is_some(),
    }
}

fn args_html(parts: &[String]) -> String {
    if parts.is_empty() {
        return String::new();
    }
    let inner: String = parts
        .iter()
        .enumerate()
        .map(|(i, p)| {
            if i == 0 {
                p.clone()
            } else {
                format!("<span class=\"sep\">,</span>{p}")
            }
        })
        .collect();
    format!("<span class=\"args\">{inner}</span>")
}

pub fn value_arg(op: &str, i: usize) -> Option<&'static str> {
    match (op, i) {
        ("attach", 0) => Some("anchor"),
        ("attach", n) if n >= 2 => Some("fit"),
        ("role", 0) => Some("role"),
        ("role", 1) => Some("limits"),
        _ => functor_glyphs::value_family(op, i),
    }
}

pub const ANCHORS: &[&str] = &[
    "top", "bottom", "center", "around", "sup", "sub", "presup", "presub", "over", "under", "left",
    "right", "next", "mid",
];

pub const LIMITS: &[&str] = &["under", "side"];

pub const ROLES: &[&str] = &[
    "ord", "large", "bin", "rel", "open", "close", "punct", "func",
];
