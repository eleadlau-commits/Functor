use crate::names::Names;
use crate::tree::{Base, Body, Op, Row, Span, Unit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
    Info,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Diag {
    pub span: Span,
    pub level: Level,
    pub text: String,
    pub hint: Option<String>,
}

pub struct Parsed {
    pub row: Row,
    pub diags: Vec<Diag>,
}

pub fn parse(src: &str, names: &Names) -> Parsed {
    run(src, names, false)
}

pub fn parse_def(src: &str, names: &Names) -> Parsed {
    run(src, names, true)
}

fn run(src: &str, names: &Names, holes: bool) -> Parsed {
    let mut p = Parser {
        chars: src.char_indices().collect(),
        len: src.len(),
        at: 0,
        names,
        diags: Vec::new(),
        holes,
    };
    let row = p.row(Ctx::Top);
    Parsed {
        row,
        diags: p.diags,
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Ctx {
    Top,
    Inside,
    Args,
}

const CLOSERS: [char; 3] = [')', ']', '}'];

fn closer_of(open: char) -> char {
    match open {
        '(' => ')',
        '[' => ']',
        _ => '}',
    }
}

fn is_open(c: char) -> bool {
    matches!(c, '(' | '[' | '{')
}

fn is_close(c: char) -> bool {
    CLOSERS.contains(&c)
}

struct Parser<'a> {
    chars: Vec<(usize, char)>,
    len: usize,
    at: usize,
    names: &'a Names,
    diags: Vec<Diag>,
    holes: bool,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).map(|c| c.1)
    }

    fn peek_at(&self, k: usize) -> Option<char> {
        self.chars.get(self.at + k).map(|c| c.1)
    }

    fn pos(&self) -> usize {
        self.chars.get(self.at).map(|c| c.0).unwrap_or(self.len)
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.at += 1;
        }
        c
    }

    fn span_from(&self, start: usize) -> Span {
        Span {
            start,
            end: self.pos(),
        }
    }

    fn diag(&mut self, span: Span, level: Level, text: &str, hint: Option<String>) {
        self.diags.push(Diag {
            span,
            level,
            text: text.to_string(),
            hint,
        });
    }

    fn skip_space(&mut self) -> bool {
        let mut any = false;
        while matches!(self.peek(), Some(c) if c.is_whitespace()) {
            self.at += 1;
            any = true;
        }
        any
    }

    fn stops(&self, ctx: Ctx, c: char) -> bool {
        match ctx {
            Ctx::Top => false,
            Ctx::Inside => c == ',' || c == ';' || is_close(c),
            Ctx::Args => c == ',' || is_close(c),
        }
    }

    fn row(&mut self, ctx: Ctx) -> Row {
        let row_start = self.pos();
        let mut units: Vec<Unit> = Vec::new();
        loop {
            let spaced = self.skip_space();
            let c = match self.peek() {
                Some(c) => c,
                None => break,
            };
            if self.stops(ctx, c) {
                break;
            }
            let first = units.len();
            let after_slots = units.last().map(|u| u.has_slots()).unwrap_or(false);
            self.unit_into(&mut units, ctx);
            if units.len() > first {
                units[first].glued = first > 0 && !spaced;
                let u = &units[first];
                if units[first].glued
                    && after_slots
                    && u.base == Base::Nil
                    && !u.chain.is_empty()
                    && !u.has_slots()
                {
                    let span = u.span;
                    self.diag(span, Level::Warning, "Operations go before scripts, so this operation acts on an empty unit.", Some("Write the operation first, as in `x.hat_1`, or use brackets: `(x_1).hat`.".into()));
                }
            }
        }
        let end = units
            .last()
            .map(|u: &Unit| u.span.end)
            .unwrap_or(row_start)
            .max(row_start);
        Row {
            units,
            span: Span {
                start: row_start,
                end,
            },
        }
    }

    fn unit_into(&mut self, out: &mut Vec<Unit>, ctx: Ctx) {
        let start = self.pos();
        let c = self.peek().unwrap();
        if c.is_ascii_alphabetic() {
            let run = self.letter_run();
            if run == "nil" {
                let mut u = Unit::new(Base::Nil, self.span_from(start));
                self.finish(&mut u, ctx);
                out.push(u);
            } else if self.names.has(&run) || run.chars().count() == 1 {
                let base = if run.chars().count() == 1 && !self.names.has(&run) {
                    Base::Letter(run.chars().next().unwrap())
                } else {
                    Base::Name(run)
                };
                let mut u = Unit::new(base, self.span_from(start));
                self.finish(&mut u, ctx);
                out.push(u);
            } else if ctx == Ctx::Args && out.is_empty() {
                let mut u = Unit::new(Base::Word(run), self.span_from(start));
                self.finish(&mut u, ctx);
                out.push(u);
            } else {
                let span = self.span_from(start);
                let spaced: String = run
                    .chars()
                    .map(|c| c.to_string())
                    .collect::<Vec<_>>()
                    .join(" ");
                self.diag(
                    span,
                    Level::Warning,
                    &format!("`{run}` is not a name, so it is read as single letters."),
                    Some(format!(
                        "For a product, write `{spaced}`. For an upright word, write `\"{run}\"`."
                    )),
                );
                let letters: Vec<char> = run.chars().collect();
                for (i, l) in letters.iter().enumerate() {
                    let s = start + i;
                    let mut u = Unit::new(
                        Base::Letter(*l),
                        Span {
                            start: s,
                            end: s + 1,
                        },
                    );
                    u.glued = i > 0;
                    if i + 1 == letters.len() {
                        u.span.end = self.pos();
                        self.finish(&mut u, ctx);
                    }
                    out.push(u);
                }
            }
            return;
        }
        let base = self.base_other(ctx);
        let mut u = Unit::new(base, self.span_from(start));
        self.finish(&mut u, ctx);
        out.push(u);
    }

    fn letter_run(&mut self) -> String {
        let mut s = String::new();
        while let Some(c) = self.peek() {
            if c.is_ascii_alphabetic() {
                s.push(c);
                self.at += 1;
            } else {
                break;
            }
        }
        s
    }

    fn base_other(&mut self, ctx: Ctx) -> Base {
        let start = self.pos();
        let c = self.peek().unwrap();
        if c == '?' && self.holes {
            self.bump();
            let mut name = String::new();
            while let Some(c) = self.peek() {
                if c.is_ascii_alphanumeric() {
                    name.push(c);
                    self.at += 1;
                } else {
                    break;
                }
            }
            return Base::Hole(name);
        }
        if c == '"' {
            self.bump();
            let mut text = String::new();
            loop {
                match self.bump() {
                    Some('"') => break,
                    Some(c) => text.push(c),
                    None => {
                        let span = self.span_from(start);
                        self.diag(
                            span,
                            Level::Error,
                            "This text has no closing quote.",
                            Some("Add `\"` at the end of the text.".into()),
                        );
                        break;
                    }
                }
            }
            return Base::Text(text);
        }
        if c.is_ascii_digit() {
            let mut n = String::new();
            while let Some(c) = self.peek() {
                if c.is_ascii_digit() {
                    n.push(c);
                    self.at += 1;
                } else {
                    break;
                }
            }
            if self.peek() == Some('.') && matches!(self.peek_at(1), Some(d) if d.is_ascii_digit())
            {
                n.push('.');
                self.at += 1;
                while let Some(c) = self.peek() {
                    if c.is_ascii_digit() {
                        n.push(c);
                        self.at += 1;
                    } else {
                        break;
                    }
                }
            }
            return Base::Number(n);
        }
        if is_open(c) {
            self.bump();
            let body = self.body();
            let close = self.close_for(c, start);
            return Base::Bracket {
                open: c,
                close,
                body,
            };
        }
        if c == '_' || c == '^' {
            return Base::Nil;
        }
        if c == '.' && matches!(self.peek_at(1), Some(l) if l.is_ascii_alphabetic()) {
            return Base::Nil;
        }
        self.bump();
        if is_close(c) && ctx == Ctx::Top {
            let span = self.span_from(start);
            self.diag(
                span,
                Level::Error,
                &format!("`{c}` closes no bracket."),
                Some("Remove it, or add the opening bracket.".into()),
            );
        }
        if c == '.' {
            let span = self.span_from(start);
            self.diag(
                span,
                Level::Error,
                "A dot must be followed by the name of an operation.",
                Some("Write a name after the dot, as in `x.hat`.".into()),
            );
        }
        Base::Sign(c)
    }

    fn close_for(&mut self, open: char, start: usize) -> char {
        match self.peek() {
            Some(c) if is_close(c) => {
                self.bump();
                c
            }
            _ => {
                let span = Span {
                    start,
                    end: start + 1,
                };
                let want = closer_of(open);
                self.diag(
                    span,
                    Level::Error,
                    &format!("`{open}` is not closed."),
                    Some(format!("Add `{want}`.")),
                );
                want
            }
        }
    }

    fn body(&mut self) -> Body {
        let mut rows: Vec<Vec<Row>> = vec![Vec::new()];
        let mut seps: Vec<(Span, bool)> = Vec::new();
        let mut grid = false;
        loop {
            let cell = self.row(Ctx::Inside);
            rows.last_mut().unwrap().push(cell);
            let spaced = self
                .chars
                .get(self.at.wrapping_sub(1))
                .map(|c| c.1.is_whitespace())
                .unwrap_or(false)
                && self.at > 0;
            match self.peek() {
                Some(',') => {
                    let s = self.pos();
                    self.bump();
                    seps.push((
                        Span {
                            start: s,
                            end: s + 1,
                        },
                        !spaced,
                    ));
                }
                Some(';') => {
                    self.bump();
                    grid = true;
                    rows.push(Vec::new());
                }
                _ => break,
            }
        }
        if grid {
            return Body::Grid(rows);
        }
        let cells = rows.pop().unwrap();
        let span = Span {
            start: cells.first().map(|c| c.span.start).unwrap_or(0),
            end: cells.last().map(|c| c.span.end).unwrap_or(0),
        };
        let mut units = Vec::new();
        for (i, cell) in cells.into_iter().enumerate() {
            if i > 0 {
                let (span, glued) = seps[i - 1];
                let mut comma = Unit::new(Base::Sign(','), span);
                comma.glued = glued && !units.is_empty();
                units.push(comma);
            }
            let mut cell_units = cell.units;
            if i > 0 {
                if let Some(first) = cell_units.first_mut() {
                    let gap = first.span.start > seps[i - 1].0.end;
                    first.glued = !gap;
                }
            }
            units.extend(cell_units);
        }
        Body::Row(Row { units, span })
    }

    fn finish(&mut self, u: &mut Unit, ctx: Ctx) {
        self.chain(u);
        self.slots(u, ctx);
        u.span.end = self.pos();
    }

    fn chain(&mut self, u: &mut Unit) {
        while self.peek() == Some('.')
            && matches!(self.peek_at(1), Some(l) if l.is_ascii_alphabetic())
        {
            let start = self.pos();
            self.bump();
            let mut name = String::new();
            while let Some(c) = self.peek() {
                if c.is_ascii_alphanumeric() {
                    name.push(c);
                    self.at += 1;
                } else {
                    break;
                }
            }
            let mut args = None;
            if self.peek() == Some('(') {
                let open = self.pos();
                self.bump();
                let mut list = Vec::new();
                loop {
                    list.push(self.row(Ctx::Args));
                    if self.peek() == Some(',') {
                        self.bump();
                    } else {
                        break;
                    }
                }
                self.close_for('(', open);
                if list.len() == 1 && list[0].units.is_empty() {
                    let span = Span {
                        start: open,
                        end: self.pos(),
                    };
                    self.diag(
                        span,
                        Level::Error,
                        &format!("`.{name}` has no input, so it takes no brackets."),
                        Some(format!("Write `.{name}`, or put an input in the brackets.")),
                    );
                }
                args = Some(list);
            }
            u.chain.push(Op {
                name,
                args,
                span: self.span_from(start),
            });
        }
    }

    fn slots(&mut self, u: &mut Unit, ctx: Ctx) {
        loop {
            let which = match self.peek() {
                Some('_') => '_',
                Some('^') => '^',
                _ => return,
            };
            let taken = if which == '_' {
                u.sub.is_some()
            } else {
                u.sup.is_some()
            };
            if taken {
                let s = self.pos();
                self.diag(
                    Span {
                        start: s,
                        end: s + 1,
                    },
                    Level::Error,
                    if which == '_' {
                        "This unit already has a subscript."
                    } else {
                        "This unit already has a superscript."
                    },
                    Some("Put both parts in one group, as in `x_(i j)`.".into()),
                );
                return;
            }
            self.bump();
            let body = self.slot_body(ctx);
            if which == '_' {
                u.sub = Some(body);
            } else {
                u.sup = Some(body);
            }
        }
    }

    fn slot_body(&mut self, ctx: Ctx) -> Body {
        let here = Body::Row(Row {
            units: Vec::new(),
            span: Span {
                start: self.pos(),
                end: self.pos(),
            },
        });
        let c = match self.peek() {
            Some(c) => c,
            None => return here,
        };
        if c.is_whitespace()
            || c == '_'
            || c == '^'
            || c == ','
            || c == ';'
            || self.stops(ctx, c)
            || is_close(c)
        {
            return here;
        }
        if c == '(' {
            let start = self.pos();
            self.bump();
            let body = self.body();
            let close = self.close_for('(', start);
            if close != ')' {
                let s = self.pos() - close.len_utf8();
                self.diag(
                    Span {
                        start: s,
                        end: s + 1,
                    },
                    Level::Error,
                    "A script group must close with `)`.",
                    Some("Use `(` and `)` around a script.".into()),
                );
            }
            return body;
        }
        let start = self.pos();
        let mut u = if c.is_ascii_alphabetic() {
            let run_start = self.at;
            let run = self.letter_run();
            if run == "nil" {
                Unit::new(Base::Nil, self.span_from(start))
            } else if self.names.has(&run) {
                Unit::new(Base::Name(run), self.span_from(start))
            } else {
                self.at = run_start + 1;
                if run.chars().count() > 1 {
                    let span = Span {
                        start,
                        end: start + run.len(),
                    };
                    let first = run.chars().next().unwrap();
                    let rest: String = run.chars().skip(1).collect();
                    self.diag(
                        span,
                        Level::Warning,
                        &format!("Only `{first}` goes in the script. `{rest}` comes after it."),
                        Some(format!(
                            "For more than one unit in a script, use brackets: `_({})`.",
                            run.chars()
                                .map(|c| c.to_string())
                                .collect::<Vec<_>>()
                                .join(" ")
                        )),
                    );
                }
                Unit::new(
                    Base::Letter(run.chars().next().unwrap()),
                    self.span_from(start),
                )
            }
        } else {
            let base = self.base_other(ctx);
            Unit::new(base, self.span_from(start))
        };
        self.chain(&mut u);
        u.span.end = self.pos();
        let span = u.span;
        Body::Row(Row {
            units: vec![u],
            span,
        })
    }
}
