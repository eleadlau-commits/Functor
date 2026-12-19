use crate::tree::{Base, Op, Row, Span, Unit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Diag {
    pub span: Span,
    pub level: Level,
    pub text: String,
}

pub struct Options<'a> {
    pub vars: bool,
    pub is_name: &'a dyn Fn(&str) -> bool,
}

pub struct Read {
    pub row: Row,
    pub diags: Vec<Diag>,
}

pub fn read(src: &str, opts: &Options) -> Read {
    let mut r = Reader {
        c: src.char_indices().collect(),
        len: src.len(),
        i: 0,
        opts,
        diags: Vec::new(),
    };
    let row = r.row(false);
    if r.i < r.c.len() {
        let at = r.pos();
        r.err(
            Span::new(at, r.len),
            "A closing bracket has no opening bracket.",
        );
    }
    Read {
        row,
        diags: r.diags,
    }
}

struct Reader<'a> {
    c: Vec<(usize, char)>,
    len: usize,
    i: usize,
    opts: &'a Options<'a>,
    diags: Vec<Diag>,
}

impl<'a> Reader<'a> {
    fn pos(&self) -> usize {
        self.c.get(self.i).map(|x| x.0).unwrap_or(self.len)
    }

    fn peek(&self) -> Option<char> {
        self.c.get(self.i).map(|x| x.1)
    }

    fn peek_at(&self, k: usize) -> Option<char> {
        self.c.get(self.i + k).map(|x| x.1)
    }

    fn err(&mut self, span: Span, text: &str) {
        self.diags.push(Diag {
            span,
            level: Level::Error,
            text: text.to_string(),
        });
    }

    fn row(&mut self, inside: bool) -> Row {
        let start = self.pos();
        let mut units = Vec::new();
        let mut glued = false;
        loop {
            match self.peek() {
                None => break,
                Some(')') => {
                    if inside {
                        break;
                    }
                    let at = self.pos();
                    self.err(
                        Span::new(at, at + 1),
                        "A closing bracket has no opening bracket.",
                    );
                    self.i += 1;
                }
                Some(c) if c.is_whitespace() => {
                    self.i += 1;
                    glued = false;
                }
                Some(_) => {
                    for mut u in self.unit() {
                        u.glued = glued && !units.is_empty();
                        units.push(u);
                        glued = true;
                    }
                }
            }
        }
        Row {
            units,
            span: Span::new(start, self.pos()),
        }
    }

    fn unit(&mut self) -> Vec<Unit> {
        let start = self.pos();
        let c = self.peek().unwrap();
        let mut out = if c == '(' {
            self.i += 1;
            let row = self.row(true);
            if self.peek() == Some(')') {
                self.i += 1;
            } else {
                self.err(Span::new(start, self.pos()), "A bracket is not closed.");
            }
            let base = if row.units.is_empty() {
                Base::Nil
            } else {
                Base::Pair(row)
            };
            vec![Unit::new(base, Span::new(start, self.pos()))]
        } else if c == '"' {
            self.i += 1;
            let mut t = String::new();
            while let Some(ch) = self.peek() {
                if ch == '"' {
                    break;
                }
                t.push(ch);
                self.i += 1;
            }
            if self.peek() == Some('"') {
                self.i += 1;
            } else {
                self.err(Span::new(start, self.pos()), "A quote is not closed.");
            }
            vec![Unit::new(Base::Text(t), Span::new(start, self.pos()))]
        } else if c.is_ascii_digit() {
            vec![self.number()]
        } else if c == '?' && self.opts.vars {
            vec![self.var()]
        } else if c.is_alphabetic() {
            self.word()
        } else if c == '.' {
            self.i += 1;
            self.err(
                Span::new(start, self.pos()),
                "A dot must follow a unit and be followed by the name of an operation.",
            );
            return Vec::new();
        } else {
            self.i += 1;
            vec![Unit::new(Base::Sign(c), Span::new(start, self.pos()))]
        };
        if let Some(last) = out.last_mut() {
            self.ops(last);
        }
        out
    }

    fn number(&mut self) -> Unit {
        let start = self.pos();
        let mut n = String::new();
        let mut dots = 0;
        while let Some(ch) = self.peek() {
            if ch.is_ascii_digit() {
                n.push(ch);
                self.i += 1;
            } else if ch == '.' && self.peek_at(1).is_some_and(|d| d.is_ascii_digit()) {
                dots += 1;
                n.push(ch);
                self.i += 1;
            } else {
                break;
            }
        }
        if dots > 1 {
            self.err(
                Span::new(start, self.pos()),
                "A number can have only one decimal point.",
            );
        }
        Unit::new(Base::Number(n), Span::new(start, self.pos()))
    }

    fn var(&mut self) -> Unit {
        let start = self.pos();
        self.i += 1;
        let name = self.letters();
        let mut ty = None;
        if self.peek() == Some(':') {
            self.i += 1;
            let t = self.letters();
            if t.is_empty() {
                self.err(
                    Span::new(start, self.pos()),
                    "A type name must follow the colon.",
                );
            }
            ty = Some(t);
        }
        if name.is_empty() && ty.is_none() {
            self.err(
                Span::new(start, self.pos()),
                "A variable needs a name, as in ?a.",
            );
        }
        Unit::new(Base::Var { name, ty }, Span::new(start, self.pos()))
    }

    fn letters(&mut self) -> String {
        let mut w = String::new();
        while let Some(ch) = self.peek() {
            if ch.is_alphabetic() {
                w.push(ch);
                self.i += 1;
            } else {
                break;
            }
        }
        w
    }

    fn word(&mut self) -> Vec<Unit> {
        let start = self.pos();
        let w = self.letters();
        let end = self.pos();
        if w.chars().count() == 1 {
            return vec![Unit::new(
                Base::Letter(w.chars().next().unwrap()),
                Span::new(start, end),
            )];
        }
        if (self.opts.is_name)(&w) || crate::is_value_word(&w) {
            return vec![Unit::new(Base::Name(w), Span::new(start, end))];
        }
        self.err(
            Span::new(start, end),
            &format!(
                "Letters glued with no space: \"{w}\". Write them with spaces, or define the name."
            ),
        );
        let mut at = start;
        w.chars()
            .enumerate()
            .map(|(k, ch)| {
                let s = at;
                at += ch.len_utf8();
                let mut u = Unit::new(Base::Letter(ch), Span::new(s, at));
                u.glued = k > 0;
                u
            })
            .collect()
    }

    fn ops(&mut self, u: &mut Unit) {
        while self.peek() == Some('.') {
            let start = self.pos();
            if !self.peek_at(1).is_some_and(|c| c.is_alphabetic()) {
                self.i += 1;
                self.err(
                    Span::new(start, self.pos()),
                    "A dot must be followed by the name of an operation.",
                );
                return;
            }
            self.i += 1;
            let name = self.letters();
            let mut input = None;
            if self.peek() == Some('(') {
                let open = self.pos();
                self.i += 1;
                let row = self.row(true);
                if self.peek() == Some(')') {
                    self.i += 1;
                } else {
                    self.err(Span::new(open, self.pos()), "A bracket is not closed.");
                }
                input = Some(row);
            }
            u.ops.push(Op {
                name,
                input,
                span: Span::new(start, self.pos()),
            });
            u.span.end = self.pos();
        }
    }
}
