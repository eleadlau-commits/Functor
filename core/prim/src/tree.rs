#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Hash)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    pub fn new(start: usize, end: usize) -> Self {
        Span { start, end }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Row {
    pub units: Vec<Unit>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Base {
    Nil,
    Letter(char),
    Number(String),
    Name(String),
    Sign(char),
    Text(String),
    Pair(Row),
    Var { name: String, ty: Option<String> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Op {
    pub name: String,
    pub input: Option<Row>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    pub base: Base,
    pub ops: Vec<Op>,
    pub span: Span,
    pub glued: bool,
    pub base_span: Span,
}

impl Unit {
    pub fn new(base: Base, span: Span) -> Self {
        Unit {
            base,
            ops: Vec::new(),
            span,
            glued: false,
            base_span: span,
        }
    }

    pub fn is_sign(&self, c: char) -> bool {
        self.ops.is_empty() && self.base == Base::Sign(c)
    }
}

impl Row {
    pub fn new(units: Vec<Unit>) -> Self {
        Row {
            units,
            span: Span::default(),
        }
    }
}

pub fn args(row: &Row) -> Vec<Row> {
    split(row, ',')
}

pub fn cells(row: &Row) -> Vec<Vec<Row>> {
    split(row, ';').iter().map(|r| split(r, ',')).collect()
}

fn split(row: &Row, sep: char) -> Vec<Row> {
    let mut out = vec![Row::default()];
    for u in &row.units {
        if u.is_sign(sep) {
            out.push(Row::default());
        } else {
            out.last_mut().unwrap().units.push(u.clone());
        }
    }
    out
}

pub fn plain(row: &Row) -> Row {
    Row {
        units: row.units.iter().map(plain_unit).collect(),
        span: Span::default(),
    }
}

pub fn plain_unit(u: &Unit) -> Unit {
    Unit {
        base: match &u.base {
            Base::Pair(r) => Base::Pair(plain(r)),
            b => b.clone(),
        },
        ops: u
            .ops
            .iter()
            .map(|o| Op {
                name: o.name.clone(),
                input: o.input.as_ref().map(plain),
                span: Span::default(),
            })
            .collect(),
        span: Span::default(),
        glued: false,
        base_span: Span::default(),
    }
}
