use functor_templates::Defs;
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
                if d.level == Level::Error {
                    return " err";
                }
                cls = " warn";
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
        for u in &row.units {
            let k = self.push(Stop {
                offset,
                depth,
                cont,
                row: row.span,
                before,
                next: Some(u.span.start),
            });
            self.unit(u, depth, k);
            before = Some(before_of(u));
            offset = u.span.end;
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
        let open = self.want;
        if open {
            let gap = if u.glued { "" } else { " gap" };
            self.html.push_str(&format!(
                "<span class=\"u{gap}{}{}\" data-b=\"{kb}\" data-s=\"{}\" data-e=\"{}\">",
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
            Base::Name(n) => {
                if open {
                    match glyph(n) {
                        Some(g) => self
                            .html
                            .push_str(&format!("<span class=\"nm\" title=\"{n}\">{g}</span>")),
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
                if open {
                    self.html.push_str(&format!(
                        "<span class=\"br\">{}</span>",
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
                        "<span class=\"br\">{}</span>",
                        esc(&c.to_string())
                    ));
                }
            }
        }
        let effs = self.defs.effective(u);
        let eff_unit = Unit {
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
                    format!(
                        "<span class=\"att\"><span class=\"core\">{cur}</span><span class=\"pl {cell}\">{}{}{extra}</span></span>",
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
                    let inner: String = parts
                        .iter()
                        .enumerate()
                        .map(|(i, p)| if i == 0 { p.clone() } else { format!("<span class=\"sep\">→</span>{p}") })
                        .collect();
                    format!("{cur}<span class=\"op cn\"><b>connect</b><span class=\"args\">{inner}</span></span>")
                }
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
                _ => format!(
                    "{cur}<span class=\"op glyph\" title=\"A template: drawn when templates come\"><b>{name}</b>{}</span>",
                    args_html(&parts)
                ),
            };
            self.html.push_str(&html);
        }
        if open {
            self.html.push_str("</span>");
        }
        if u.sub.is_some() || u.sup.is_some() {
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
        _ => functor_glyphs::value_family(op, i),
    }
}

pub const ANCHORS: &[&str] = &[
    "top", "bottom", "center", "around", "sup", "sub", "presup", "presub", "over", "under", "left",
    "right", "next", "mid",
];

pub const ROLES: &[&str] = &[
    "ord", "large", "bin", "rel", "open", "close", "punct", "func",
];
