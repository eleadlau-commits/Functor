mod load;
mod long;
mod print;
mod reader;

use functor_prim::{Base, Span};
use std::collections::{HashMap, HashSet};

pub use functor_prim::{Diag, Level};
pub use load::LineDiag;

pub const PRIMITIVE_OPS: &[&str] = &[
    "alphabet", "deform", "join", "clip", "fill", "attach", "connect", "grid", "role",
];

pub const STD: &str = include_str!("../../std/math.fn");

static STD_NOW: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);

pub fn set_std(text: Option<String>) {
    *STD_NOW.write().unwrap() = text.filter(|t| t != STD);
}

pub fn std_text() -> String {
    STD_NOW.read().unwrap().clone().unwrap_or_else(|| STD.to_string())
}

pub fn std_changed() -> bool {
    STD_NOW.read().unwrap().is_some()
}

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Atom(Base, Span),
    Pair(Vec<Node>, Span),
    Op {
        subject: Box<Node>,
        name: String,
        input: Option<Vec<Node>>,
        span: Span,
    },
    App {
        def: usize,
        binds: Vec<Node>,
        span: Span,
    },
}

impl Node {
    pub fn span(&self) -> Span {
        match self {
            Node::Atom(_, s) | Node::Pair(_, s) => *s,
            Node::Op { span, .. } | Node::App { span, .. } => *span,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Name,
    Member,
    Dot,
    Chain,
    Unit,
}

#[derive(Clone, Debug)]
pub struct Def {
    pub left: Vec<Node>,
    pub left_text: String,
    pub right: functor_prim::Unit,
    pub meaning: Option<String>,
    pub vars: Vec<String>,
    pub class: Class,
    pub word: Option<String>,
    pub extends: Option<String>,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub enum TypeBody {
    Members(Vec<String>),
    Shapes(Vec<Node>),
}

#[derive(Clone, Debug)]
pub struct Type {
    pub name: String,
    pub meaning: Option<String>,
    pub body: TypeBody,
}

pub struct Defs {
    pub defs: Vec<Def>,
    pub types: HashMap<String, Type>,
    pub diags: Vec<LineDiag>,
    words: HashSet<String>,
    dots: HashSet<String>,
    anchor_signs: HashSet<char>,
    glyph_name: Box<dyn Fn(&str) -> bool + Send + Sync>,
    chain_order: Vec<usize>,
    unit_order: Vec<usize>,
}

pub struct Short {
    pub row: Vec<Node>,
    pub diags: Vec<Diag>,
}

impl Defs {
    pub fn std() -> Defs {
        Self::load(&std_text(), Box::new(|_| false))
    }

    pub fn std_with(user: &str, glyph_name: Box<dyn Fn(&str) -> bool + Send + Sync>) -> Defs {
        let mut text = std_text();
        text.push('\n');
        text.push_str(user);
        Self::load(&text, glyph_name)
    }

    pub fn read(&self, src: &str) -> Short {
        reader::read(self, src, false)
    }

    pub fn expand(&self, short: &Short) -> functor_prim::Row {
        long::expand(self, &short.row)
    }

    pub fn long(&self, src: &str) -> functor_prim::Row {
        self.expand(&self.read(src))
    }

    pub fn pure_long(&self, src: &str) -> functor_prim::Row {
        long::pure(&self.long(src))
    }

    pub fn canonical(&self, src: &str) -> String {
        print::canonical(self, &self.read(src).row)
    }

    pub fn pure(&self, src: &str) -> String {
        print::pure(self, src)
    }

    pub fn errors(&self, src: &str) -> Vec<String> {
        self.read(src)
            .diags
            .into_iter()
            .filter(|d| d.level == Level::Error)
            .map(|d| d.text)
            .collect()
    }

    pub fn warnings(&self, src: &str) -> Vec<String> {
        self.read(src)
            .diags
            .into_iter()
            .filter(|d| d.level == Level::Warning)
            .map(|d| d.text)
            .collect()
    }

    pub fn is_object_text(&self, src: &str) -> bool {
        let r = self.read(src);
        r.row.len() == 1 && print::is_object(self, &r.row[0])
    }

    pub fn atoms(&self, src: &str) -> Vec<Span> {
        reader::atoms(self, src)
    }

    pub fn anchor_def(&self, c: char) -> Option<Class> {
        self.defs.iter().find_map(|d| match d.left.as_slice() {
            [Node::Atom(Base::Var { .. }, _), Node::Atom(Base::Sign(s), _), Node::Atom(Base::Var { .. }, _)] if *s == c => Some(d.class),
            _ => None,
        })
    }

    pub fn is_word(&self, w: &str) -> bool {
        self.words.contains(w) || (self.glyph_name)(w) || functor_prim::is_value_word(w)
    }

    pub fn takes_input(&self, w: &str) -> bool {
        fn tys(n: &Node, out: &mut Vec<String>) {
            match n {
                Node::Atom(Base::Var { ty: Some(t), .. }, _) => out.push(t.clone()),
                Node::Atom(..) => {}
                Node::Pair(r, _) => r.iter().for_each(|x| tys(x, out)),
                Node::Op { subject, input, .. } => {
                    tys(subject, out);
                    if let Some(i) = input {
                        i.iter().for_each(|x| tys(x, out));
                    }
                }
                Node::App { binds, .. } => binds.iter().for_each(|x| tys(x, out)),
            }
        }
        let mut open: Vec<String> = self
            .defs
            .iter()
            .filter_map(|d| match d.left.as_slice() {
                [Node::Atom(Base::Var { ty: Some(t), .. }, _), Node::Atom(Base::Var { .. }, _), ..] => Some(t.clone()),
                _ => None,
            })
            .collect();
        let mut seen: HashSet<String> = HashSet::new();
        while let Some(t) = open.pop() {
            if !seen.insert(t.clone()) {
                continue;
            }
            match self.types.get(&t).map(|x| &x.body) {
                Some(TypeBody::Members(m)) if m.iter().any(|x| x == w) => return true,
                Some(TypeBody::Shapes(sh)) => sh.iter().for_each(|n| tys(n, &mut open)),
                _ => {}
            }
        }
        false
    }

    pub fn is_dot(&self, w: &str) -> bool {
        self.dots.contains(w) || PRIMITIVE_OPS.contains(&w)
    }

    pub fn objects(&self, src: &str) -> Vec<Span> {
        let short = self.read(src);
        let mut out = Vec::new();
        fn walk(n: &Node, defs: &Defs, out: &mut Vec<Span>, top: bool) {
            match n {
                Node::Atom(..) => {
                    if top {
                        out.push(n.span())
                    }
                }
                Node::Pair(row, s) => {
                    out.push(*s);
                    for c in row {
                        walk(c, defs, out, false);
                    }
                }
                Node::Op {
                    subject,
                    input,
                    span,
                    ..
                } => {
                    if top {
                        out.push(*span);
                    }
                    walk(subject, defs, out, false);
                    for c in input.iter().flatten() {
                        walk(c, defs, out, false);
                    }
                }
                Node::App { def, binds, span } => {
                    let d = &defs.defs[*def];
                    if top
                        || matches!(
                            d.class,
                            Class::Dot | Class::Chain | Class::Unit | Class::Name
                        )
                    {
                        out.push(*span);
                    }
                    for b in binds {
                        walk(b, defs, out, false);
                    }
                }
            }
        }
        for n in &short.row {
            walk(n, self, &mut out, true);
        }
        out.sort_by_key(|s| (s.start, std::cmp::Reverse(s.end)));
        out.dedup();
        out
    }

    pub fn wholes(&self, src: &str) -> Vec<(Span, Vec<Span>)> {
        fn walk(n: &Node, out: &mut Vec<(Span, Vec<Span>)>) {
            match n {
                Node::Atom(..) => {}
                Node::Pair(row, _) => row.iter().for_each(|c| walk(c, out)),
                Node::Op { subject, input, span, .. } => {
                    let mut parts = vec![subject.span()];
                    if let Some(r) = input {
                        if let (Some(f), Some(l)) = (r.first(), r.last()) {
                            parts.push(Span::new(f.span().start, l.span().end));
                        }
                    }
                    out.push((*span, parts));
                    walk(subject, out);
                    input.iter().flatten().for_each(|c| walk(c, out));
                }
                Node::App { binds, span, .. } => {
                    out.push((*span, binds.iter().map(|b| b.span()).collect()));
                    binds.iter().for_each(|b| walk(b, out));
                }
            }
        }
        let mut out = Vec::new();
        for n in &self.read(src).row {
            walk(n, &mut out);
        }
        out
    }
}
