use crate::{Class, Defs, Node, TypeBody};
use functor_prim::{Base, Diag, Level, Span};

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Open,
    Close,
    Space,
    Text(String),
    Num(String),
    Word(String),
    Letter(char),
    Sign(char),
    Dot(String),
    Var(String, Option<String>),
}

struct T {
    tok: Tok,
    span: Span,
}

pub(crate) fn read(defs: &Defs, src: &str, vars: bool) -> crate::Short {
    let mut diags = Vec::new();
    let toks = lex(defs, src, vars, &mut diags);
    let mut r = R {
        defs,
        toks,
        i: 0,
        diags,
        src_len: src.len(),
    };
    let row = r.row(false);
    if r.i < r.toks.len() {
        let s = r.toks[r.i].span;
        r.err(s, "A closing bracket has no opening bracket.");
    }
    crate::Short {
        row,
        diags: r.diags,
    }
}

pub(crate) fn atoms(defs: &Defs, src: &str) -> Vec<Span> {
    let mut diags = Vec::new();
    lex(defs, src, false, &mut diags)
        .into_iter()
        .filter(|t| match &t.tok {
            Tok::Word(w) => w.chars().count() > 1,
            Tok::Num(n) => n.len() > 1,
            Tok::Dot(_) | Tok::Var(..) => true,
            _ => false,
        })
        .map(|t| t.span)
        .collect()
}

pub(crate) fn read_pattern(defs: &Defs, src: &str, chain: bool) -> (Vec<Node>, Vec<Diag>) {
    let mut diags = Vec::new();
    let toks = lex(defs, src, true, &mut diags);
    let mut r = R {
        defs,
        toks,
        i: 0,
        diags,
        src_len: src.len(),
    };
    let mut items = Vec::new();
    while r.i < r.toks.len() {
        if r.toks[r.i].tok == Tok::Space {
            r.i += 1;
            continue;
        }
        match r.u0() {
            Some(n) => items.push(n),
            None => r.i += 1,
        }
    }
    if chain {
        items = r.chain_stage(items, true);
    }
    (items, r.diags)
}

fn lex(defs: &Defs, src: &str, vars: bool, diags: &mut Vec<Diag>) -> Vec<T> {
    let c: Vec<(usize, char)> = src.char_indices().collect();
    let end = src.len();
    let at = |k: usize| c.get(k).map(|x| x.0).unwrap_or(end);
    let mut out = Vec::new();
    let mut k = 0;
    while k < c.len() {
        let ch = c[k].1;
        let s = at(k);
        if ch.is_whitespace() {
            while k < c.len() && c[k].1.is_whitespace() {
                k += 1;
            }
            out.push(T {
                tok: Tok::Space,
                span: Span::new(s, at(k)),
            });
        } else if ch == '(' || ch == ')' {
            k += 1;
            out.push(T {
                tok: if ch == '(' { Tok::Open } else { Tok::Close },
                span: Span::new(s, at(k)),
            });
        } else if ch == '"' {
            k += 1;
            let mut t = String::new();
            while k < c.len() && c[k].1 != '"' {
                t.push(c[k].1);
                k += 1;
            }
            if k < c.len() {
                k += 1;
            } else {
                diags.push(err(Span::new(s, at(k)), "A quote is not closed."));
            }
            out.push(T {
                tok: Tok::Text(t),
                span: Span::new(s, at(k)),
            });
        } else if ch.is_ascii_digit() {
            let mut n = String::new();
            let mut dots = 0;
            while k < c.len() {
                let d = c[k].1;
                if d.is_ascii_digit() {
                    n.push(d);
                    k += 1;
                } else if d == '.' && c.get(k + 1).is_some_and(|x| x.1.is_ascii_digit()) {
                    dots += 1;
                    n.push(d);
                    k += 1;
                } else {
                    break;
                }
            }
            if dots > 1 {
                diags.push(err(
                    Span::new(s, at(k)),
                    "A number can have only one decimal point.",
                ));
            }
            out.push(T {
                tok: Tok::Num(n),
                span: Span::new(s, at(k)),
            });
        } else if ch == '?' && vars {
            k += 1;
            let mut name = String::new();
            while k < c.len() && c[k].1.is_alphabetic() {
                name.push(c[k].1);
                k += 1;
            }
            let mut ty = None;
            if k < c.len() && c[k].1 == ':' {
                k += 1;
                let mut t = String::new();
                while k < c.len() && c[k].1.is_alphabetic() {
                    t.push(c[k].1);
                    k += 1;
                }
                ty = Some(t);
            }
            out.push(T {
                tok: Tok::Var(name, ty),
                span: Span::new(s, at(k)),
            });
        } else if ch == '.' {
            let mut j = k + 1;
            let mut w = String::new();
            while j < c.len() && c[j].1.is_alphabetic() {
                w.push(c[j].1);
                j += 1;
            }
            if w.is_empty() {
                k += 1;
                diags.push(err(
                    Span::new(s, at(k)),
                    "A dot must be followed by the name of an operation.",
                ));
                continue;
            }
            let chars: Vec<char> = w.chars().collect();
            let mut take = 0;
            for n in (1..=chars.len()).rev() {
                let p: String = chars[..n].iter().collect();
                if defs.is_dot(&p) {
                    take = n;
                    break;
                }
            }
            if take == 0 {
                let e = at(j);
                diags.push(err(
                    Span::new(s, e),
                    &format!("\"{w}\" is not an operation."),
                ));
                k = j;
                continue;
            }
            let name: String = chars[..take].iter().collect();
            k += 1 + take;
            out.push(T {
                tok: Tok::Dot(name),
                span: Span::new(s, at(k)),
            });
        } else if ch.is_alphabetic() {
            let mut j = k;
            let mut w: Vec<char> = Vec::new();
            while j < c.len() && c[j].1.is_alphabetic() {
                w.push(c[j].1);
                j += 1;
            }
            let mut p = 0;
            let mut loose = 0;
            let mut loose_start = 0;
            let run_start = k;
            let mut pieces: Vec<T> = Vec::new();
            while p < w.len() {
                let mut take = 0;
                for n in (2..=w.len() - p).rev() {
                    let cand: String = w[p..p + n].iter().collect();
                    if defs.is_word(&cand) {
                        take = n;
                        break;
                    }
                }
                let s0 = at(run_start + p);
                if take > 0 && p == 0 && take < w.len() && !defs.takes_input(&w[..take].iter().collect::<String>()) {
                    let all: String = w.iter().collect();
                    let cand: String = w[..take].iter().collect();
                    let rest: String = w[take..].iter().collect();
                    diags.push(warn(
                        Span::new(at(run_start), at(j)),
                        &format!("\"{all}\" is not a name, so it is read as {cand} then {rest}. Write the spaces, or define \"{all}\"."),
                    ));
                }
                if take > 0 && p > 0 {
                    let all: String = w.iter().collect();
                    let before: String = w[..p].iter().collect();
                    let cand: String = w[p..p + take].iter().collect();
                    diags.push(warn(
                        Span::new(at(run_start), at(j)),
                        &format!("\"{all}\" is not a name, so the name {cand} is read after {before}. Write the spaces, or define \"{all}\"."),
                    ));
                }
                if take > 0 {
                    if loose >= 2 {
                        diags.push(warn(
                            Span::new(at(run_start + loose_start), s0),
                            "Letters glued with no name: they are read one by one. The canonical print adds spaces.",
                        ));
                    }
                    loose = 0;
                    let cand: String = w[p..p + take].iter().collect();
                    p += take;
                    pieces.push(T {
                        tok: Tok::Word(cand),
                        span: Span::new(s0, at(run_start + p)),
                    });
                } else {
                    let ch = w[p];
                    if defs.is_letter_word(ch) {
                        if loose >= 2 {
                            diags.push(warn(
                                Span::new(at(run_start + loose_start), s0),
                                "Letters glued with no name: they are read one by one. The canonical print adds spaces.",
                            ));
                        }
                        loose = 0;
                        p += 1;
                        pieces.push(T {
                            tok: Tok::Word(ch.to_string()),
                            span: Span::new(s0, at(run_start + p)),
                        });
                        continue;
                    }
                    if loose == 0 {
                        loose_start = p;
                    }
                    loose += 1;
                    p += 1;
                    pieces.push(T {
                        tok: if defs.is_letter_word(ch) {
                            Tok::Word(ch.to_string())
                        } else {
                            Tok::Letter(ch)
                        },
                        span: Span::new(s0, at(run_start + p)),
                    });
                }
            }
            if loose >= 2 {
                diags.push(warn(
                    Span::new(at(run_start + loose_start), at(j)),
                    "Letters glued with no name: they are read one by one. The canonical print adds spaces.",
                ));
            }
            out.extend(pieces);
            k = j;
        } else {
            k += 1;
            out.push(T {
                tok: Tok::Sign(ch),
                span: Span::new(s, at(k)),
            });
        }
    }
    out
}

fn err(span: Span, text: &str) -> Diag {
    Diag {
        span,
        level: Level::Error,
        text: text.to_string(),
    }
}

fn warn(span: Span, text: &str) -> Diag {
    Diag {
        span,
        level: Level::Warning,
        text: text.to_string(),
    }
}

struct R<'a> {
    defs: &'a Defs,
    toks: Vec<T>,
    i: usize,
    diags: Vec<Diag>,
    src_len: usize,
}

fn join(a: Span, b: Span) -> Span {
    Span::new(a.start.min(b.start), a.end.max(b.end))
}

impl<'a> R<'a> {
    fn err(&mut self, span: Span, text: &str) {
        let d = err(span, text);
        if !self.diags.contains(&d) {
            self.diags.push(d);
        }
    }

    fn here(&self) -> Span {
        self.toks
            .get(self.i)
            .map(|t| t.span)
            .unwrap_or(Span::new(self.src_len, self.src_len))
    }

    fn row(&mut self, inside: bool) -> Vec<Node> {
        let mut out = Vec::new();
        let mut group: Vec<Node> = Vec::new();
        loop {
            match self.toks.get(self.i).map(|t| &t.tok) {
                None => break,
                Some(Tok::Close) => {
                    if inside {
                        break;
                    }
                    let s = self.here();
                    self.err(s, "A closing bracket has no opening bracket.");
                    self.i += 1;
                }
                Some(Tok::Space) => {
                    self.i += 1;
                    let g = std::mem::take(&mut group);
                    out.extend(self.group(g));
                }
                Some(_) => match self.u0() {
                    Some(n) => group.push(n),
                    None => {}
                },
            }
        }
        let g = std::mem::take(&mut group);
        out.extend(self.group(g));
        out
    }

    fn group(&mut self, items: Vec<Node>) -> Vec<Node> {
        if items.is_empty() {
            return items;
        }
        let mut cur = items;
        for _ in 0..8 {
            let b = self.chain_stage(cur.clone(), false);
            let c = self.unit_stage(b.clone());
            let done = c == cur;
            cur = c;
            if done {
                break;
            }
        }
        for n in &cur {
            if let Node::Atom(Base::Sign(c), s) = n {
                if self.defs.anchor_signs.contains(c) {
                    let s = *s;
                    self.err(
                        s,
                        &format!("The anchor {c} is found, but what is around it does not fit any definition."),
                    );
                }
            }
        }
        cur
    }

    fn u0(&mut self) -> Option<Node> {
        let t = self.toks.get(self.i)?;
        let span = t.span;
        let tok = t.tok.clone();
        self.i += 1;
        let mut node = match tok {
            Tok::Open => {
                let inner = self.row(true);
                let close = self.here();
                if matches!(self.toks.get(self.i).map(|t| &t.tok), Some(Tok::Close)) {
                    self.i += 1;
                } else {
                    self.err(span, "A bracket is not closed.");
                }
                let s = Span::new(span.start, close.end.max(span.end));
                if inner.is_empty() {
                    Node::Atom(Base::Nil, s)
                } else {
                    Node::Pair(inner, s)
                }
            }
            Tok::Close | Tok::Space => return None,
            Tok::Text(t) => Node::Atom(Base::Text(t), span),
            Tok::Num(n) => Node::Atom(Base::Number(n), span),
            Tok::Letter(c) => self.word_node(&c.to_string(), span),
            Tok::Word(w) => self.word_node(&w, span),
            Tok::Sign(c) => Node::Atom(Base::Sign(c), span),
            Tok::Var(name, ty) => Node::Atom(Base::Var { name, ty }, span),
            Tok::Dot(_) => {
                self.err(span, "A dot must follow a unit.");
                return None;
            }
        };
        while let Some(Tok::Dot(name)) = self.toks.get(self.i).map(|t| t.tok.clone()) {
            let dspan = self.toks[self.i].span;
            self.i += 1;
            if let Some(d) = self.defs.dot_def(&name) {
                let def = &self.defs.defs[d];
                let extra = def.vars.len() - 1;
                let mut binds = vec![node];
                for _ in 0..extra {
                    if matches!(
                        self.toks.get(self.i).map(|t| &t.tok),
                        None | Some(Tok::Space) | Some(Tok::Close)
                    ) {
                        self.err(dspan, &format!(".{name} needs an input."));
                        binds.push(Node::Atom(Base::Nil, dspan));
                        continue;
                    }
                    match self.u0_plain() {
                        Some(n) => binds.push(n),
                        None => binds.push(Node::Atom(Base::Nil, dspan)),
                    }
                }
                if extra == 0 && matches!(self.toks.get(self.i).map(|t| &t.tok), Some(Tok::Open)) {
                    let s = self.here();
                    self.err(
                        join(dspan, s),
                        &format!(".{name} takes no input. To give an input to the whole unit, put it in brackets: (x.{name})(y)."),
                    );
                }
                let s = binds.iter().fold(binds[0].span(), |a, b| join(a, b.span()));
                node = Node::App {
                    def: d,
                    binds,
                    span: join(s, dspan),
                };
            } else {
                let mut input = None;
                let mut end = dspan;
                if matches!(self.toks.get(self.i).map(|t| &t.tok), Some(Tok::Open)) {
                    let open = self.here();
                    self.i += 1;
                    let inner = self.row(true);
                    end = self.here();
                    if matches!(self.toks.get(self.i).map(|t| &t.tok), Some(Tok::Close)) {
                        self.i += 1;
                    } else {
                        self.err(open, "A bracket is not closed.");
                    }
                    input = Some(inner);
                }
                let s = join(node.span(), end);
                node = Node::Op {
                    subject: Box::new(node),
                    name,
                    input,
                    span: s,
                };
            }
        }
        Some(node)
    }

    fn u0_plain(&mut self) -> Option<Node> {
        self.u0()
    }

    fn word_node(&self, w: &str, span: Span) -> Node {
        let mut node = if let Some(d) = self.defs.name_def(w) {
            Node::App {
                def: d,
                binds: Vec::new(),
                span,
            }
        } else if w.chars().count() == 1 {
            Node::Atom(Base::Letter(w.chars().next().unwrap()), span)
        } else {
            Node::Atom(Base::Name(w.to_string()), span)
        };
        for d in self.defs.member_defs(w) {
            node = Node::App {
                def: d,
                binds: vec![node],
                span,
            };
        }
        node
    }

    pub(crate) fn chain_stage(&mut self, v: Vec<Node>, pattern: bool) -> Vec<Node> {
        let defs = self.defs;
        let mut out = Vec::new();
        let mut i = 0;
        while i < v.len() {
            let mut cur = v[i].clone();
            let mut j = i + 1;
            let mut extended = false;
            let mut typed_used = false;
            loop {
                let mut found = None;
                for &d in &defs.chain_order {
                    let def = &defs.defs[d];
                    let pat = &def.left;
                    let first_var = matches!(pat[0], Node::Atom(Base::Var { .. }, _));
                    if !first_var && extended {
                        continue;
                    }
                    if j + pat.len() - 1 > v.len() {
                        continue;
                    }
                    let mut binds = Vec::new();
                    if !defs.match_item(&pat[0], &cur, &mut binds, pattern) {
                        continue;
                    }
                    let mut ok = true;
                    for (k, p) in pat[1..].iter().enumerate() {
                        if !defs.match_item(p, &v[j + k], &mut binds, pattern) {
                            ok = false;
                            break;
                        }
                    }
                    if ok {
                        found = Some((d, binds, pat.len() - 1));
                        break;
                    }
                }
                match found {
                    Some((d, binds, used)) => {
                        let end = if used > 0 {
                            v[j + used - 1].span()
                        } else {
                            cur.span()
                        };
                        let span = join(cur.span(), end);
                        if matches!(
                            defs.defs[d].left[0],
                            Node::Atom(Base::Var { ty: Some(_), .. }, _)
                        ) {
                            typed_used = true;
                        }
                        let ordered = defs.order_binds(d, binds);
                        cur = Node::App {
                            def: d,
                            binds: ordered,
                            span,
                        };
                        j += used;
                        extended = true;
                    }
                    None => break,
                }
            }
            if !pattern && !typed_used && !defs.spine_typed(&cur) && j < v.len() {
                if let Some(t) = defs.anchor_type_of(&cur) {
                    if !matches!(v[j], Node::Atom(Base::Sign(_), _)) {
                        let s = cur.span();
                        self.err(
                            s,
                            &format!("This shape is not in the type {t}. Add it to the type, or write an alternative definition."),
                        );
                    }
                }
            }
            out.push(cur);
            i = j;
        }
        out
    }

    fn unit_stage(&mut self, v: Vec<Node>) -> Vec<Node> {
        let defs = self.defs;
        let mut matches: Vec<(usize, usize, usize, Vec<(String, Node)>)> = Vec::new();
        for &d in &defs.unit_order {
            let pat = &defs.defs[d].left;
            if pat.len() > v.len() {
                continue;
            }
            for i in 0..=v.len() - pat.len() {
                let mut binds = Vec::new();
                if pat
                    .iter()
                    .enumerate()
                    .all(|(k, p)| defs.match_item(p, &v[i + k], &mut binds, false))
                {
                    matches.push((i, i + pat.len(), d, binds));
                }
            }
        }
        if matches.is_empty() {
            return v;
        }
        matches.sort_by_key(|m| (m.0, std::cmp::Reverse(m.1)));
        let mut taken: Vec<(usize, usize, usize, Vec<(String, Node)>)> = Vec::new();
        for m in matches {
            if let Some(last) = taken.last() {
                if m.0 < last.1 {
                    if m.2 != last.2 || m.0 != last.0 {
                        let s = join(v[last.0].span(), v[m.1 - 1].span());
                        self.err(
                            s,
                            "Not well-defined: two definitions claim the same unit. Add brackets, as in (a/b)/c.",
                        );
                    }
                    continue;
                }
            }
            taken.push(m);
        }
        let mut out = Vec::new();
        let mut i = 0;
        let mut t = taken.into_iter().peekable();
        while i < v.len() {
            if t.peek().is_some_and(|m| m.0 == i) {
                let (s, e, d, binds) = t.next().unwrap();
                let span = join(v[s].span(), v[e - 1].span());
                out.push(Node::App {
                    def: d,
                    binds: defs.order_binds(d, binds),
                    span,
                });
                i = e;
            } else {
                out.push(v[i].clone());
                i += 1;
            }
        }
        out
    }
}

impl Defs {
    pub(crate) fn match_item(
        &self,
        pat: &Node,
        node: &Node,
        binds: &mut Vec<(String, Node)>,
        pattern: bool,
    ) -> bool {
        match (pat, node) {
            (Node::Atom(Base::Var { name, ty }, _), _) => {
                if let Node::Atom(Base::Sign(c), _) = node {
                    if self.anchor_signs.contains(c) || matches!(c, ':' | ',' | ';' | '\'') {
                        return false;
                    }
                }
                if !pattern || !matches!(node, Node::Atom(Base::Var { .. }, _)) {
                    if let Some(t) = ty {
                        if !self.has_type(node, t) {
                            return false;
                        }
                    }
                } else if let (Some(t), Node::Atom(Base::Var { ty: Some(t2), .. }, _)) = (ty, node)
                {
                    if t != t2 {
                        return false;
                    }
                }
                if !name.is_empty() {
                    if let Some((_, prev)) = binds.iter().find(|(n, _)| n == name) {
                        return same(prev, node);
                    }
                }
                binds.push((name.clone(), node.clone()));
                true
            }
            (Node::Atom(a, _), Node::Atom(b, _)) => a == b,
            (Node::Pair(a, _), Node::Pair(b, _)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b)
                        .all(|(x, y)| self.match_item(x, y, binds, pattern))
            }
            (
                Node::Op {
                    subject: s1,
                    name: n1,
                    input: i1,
                    ..
                },
                Node::Op {
                    subject: s2,
                    name: n2,
                    input: i2,
                    ..
                },
            ) => {
                n1 == n2
                    && self.match_item(s1, s2, binds, pattern)
                    && match (i1, i2) {
                        (None, None) => true,
                        (Some(a), Some(b)) => {
                            a.len() == b.len()
                                && a.iter()
                                    .zip(b)
                                    .all(|(x, y)| self.match_item(x, y, binds, pattern))
                        }
                        _ => false,
                    }
            }
            (
                Node::App {
                    def: d1, binds: b1, ..
                },
                Node::App {
                    def: d2, binds: b2, ..
                },
            ) => {
                if d1 == d2 {
                    b1.len() == b2.len()
                        && b1
                            .iter()
                            .zip(b2)
                            .all(|(x, y)| self.match_item(x, y, binds, pattern))
                } else if self.defs[*d2].class == Class::Member {
                    self.match_item(pat, &b2[0], binds, pattern)
                } else if self.defs[*d1].class == Class::Member {
                    self.match_item(&b1[0], node, binds, pattern)
                } else {
                    false
                }
            }
            (_, Node::App { def, binds: b2, .. }) if self.defs[*def].class == Class::Member => {
                self.match_item(pat, &b2[0], binds, pattern)
            }
            (Node::App { def, binds: b1, .. }, _) if self.defs[*def].class == Class::Member => {
                self.match_item(&b1[0], node, binds, pattern)
            }
            _ => false,
        }
    }

    pub(crate) fn is_letter_word(&self, c: char) -> bool {
        let w = c.to_string();
        self.words.contains(&w) || (self.glyph_name)(&w)
    }

    fn spine_typed(&self, n: &Node) -> bool {
        match n {
            Node::App { def, binds, .. } => {
                let d = &self.defs[*def];
                if matches!(
                    d.left.first(),
                    Some(Node::Atom(Base::Var { ty: Some(_), .. }, _))
                ) {
                    return true;
                }
                d.class == Class::Chain && !binds.is_empty() && self.spine_typed(&binds[0])
            }
            _ => false,
        }
    }

    pub(crate) fn word_of(&self, n: &Node) -> Option<String> {
        match n {
            Node::Atom(Base::Name(w), _) => Some(w.clone()),
            Node::Atom(Base::Letter(c), _) => Some(c.to_string()),
            Node::App { def, binds, .. } => {
                let d = &self.defs[*def];
                match d.class {
                    Class::Name => d.word.clone(),
                    Class::Member => self.word_of(&binds[0]),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub(crate) fn has_type(&self, n: &Node, t: &str) -> bool {
        if let Node::Pair(inner, _) = n {
            if inner.len() == 1 {
                return self.has_type(&inner[0], t);
            }
        }
        let Some(ty) = self.types.get(t) else {
            return false;
        };
        match &ty.body {
            TypeBody::Members(m) => self.word_of(n).is_some_and(|w| m.contains(&w)),
            TypeBody::Shapes(shapes) => shapes.iter().any(|s| {
                let mut b = Vec::new();
                self.match_item(s, n, &mut b, false)
            }),
        }
    }

    fn anchor_type_of(&self, n: &Node) -> Option<String> {
        for &d in &self.chain_order {
            let def = &self.defs[d];
            if let Node::Atom(Base::Var { ty: Some(t), .. }, _) = &def.left[0] {
                if self.root_member(n, t) && !self.has_type(n, t) {
                    return Some(t.clone());
                }
            }
        }
        None
    }

    fn root_member(&self, n: &Node, t: &str) -> bool {
        let Some(ty) = self.types.get(t) else {
            return false;
        };
        let TypeBody::Shapes(shapes) = &ty.body else {
            return false;
        };
        let mut cur = n;
        loop {
            match cur {
                Node::App { def, binds, .. }
                    if !binds.is_empty() && self.defs[*def].class != Class::Member =>
                {
                    cur = &binds[0];
                }
                Node::Op { subject, .. } => cur = subject,
                _ => break,
            }
        }
        shapes.iter().any(|s| {
            if let Node::Atom(Base::Var { ty: Some(mt), .. }, _) = s {
                self.has_type(cur, mt)
            } else {
                false
            }
        })
    }

    pub(crate) fn order_binds(&self, d: usize, binds: Vec<(String, Node)>) -> Vec<Node> {
        self.defs[d]
            .vars
            .iter()
            .map(|v| {
                binds
                    .iter()
                    .find(|(n, _)| n == v)
                    .map(|(_, n)| n.clone())
                    .unwrap_or(Node::Atom(Base::Nil, Span::default()))
            })
            .collect()
    }
}

pub(crate) fn same(a: &Node, b: &Node) -> bool {
    strip(a) == strip(b)
}

pub(crate) fn strip(n: &Node) -> Node {
    let z = Span::default();
    match n {
        Node::Atom(b, _) => Node::Atom(b.clone(), z),
        Node::Pair(r, _) => Node::Pair(r.iter().map(strip).collect(), z),
        Node::Op {
            subject,
            name,
            input,
            ..
        } => Node::Op {
            subject: Box::new(strip(subject)),
            name: name.clone(),
            input: input.as_ref().map(|r| r.iter().map(strip).collect()),
            span: z,
        },
        Node::App { def, binds, .. } => Node::App {
            def: *def,
            binds: binds.iter().map(strip).collect(),
            span: z,
        },
    }
}
