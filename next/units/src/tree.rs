#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Row {
    pub units: Vec<Unit>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    Row(Row),
    Grid(Vec<Vec<Row>>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Op {
    pub name: String,
    pub args: Option<Vec<Row>>,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Base {
    Nil,
    Name(String),
    Letter(char),
    Number(String),
    Sign(char),
    Text(String),
    Word(String),
    Hole(String),
    Bracket { open: char, close: char, body: Body },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    pub base: Base,
    pub chain: Vec<Op>,
    pub sub: Option<Body>,
    pub sup: Option<Body>,
    pub glued: bool,
    pub span: Span,
}

impl Unit {
    pub fn new(base: Base, span: Span) -> Self {
        Unit {
            base,
            chain: Vec::new(),
            sub: None,
            sup: None,
            glued: false,
            span,
        }
    }

    pub fn has_slots(&self) -> bool {
        self.sub.is_some() || self.sup.is_some()
    }
}

impl Body {
    pub fn empty() -> Self {
        Body::Row(Row::default())
    }
}

pub fn plain(row: &Row) -> Row {
    Row {
        units: row.units.iter().map(plain_unit).collect(),
        span: Span::default(),
    }
}

fn plain_unit(u: &Unit) -> Unit {
    Unit {
        base: match &u.base {
            Base::Bracket { open, close, body } => Base::Bracket {
                open: *open,
                close: *close,
                body: plain_body(body),
            },
            b => b.clone(),
        },
        chain: u
            .chain
            .iter()
            .map(|o| Op {
                name: o.name.clone(),
                args: o.args.as_ref().map(|a| a.iter().map(plain).collect()),
                span: Span::default(),
            })
            .collect(),
        sub: u.sub.as_ref().map(plain_body),
        sup: u.sup.as_ref().map(plain_body),
        glued: false,
        span: Span::default(),
    }
}

fn plain_body(b: &Body) -> Body {
    match b {
        Body::Row(r) => Body::Row(plain(r)),
        Body::Grid(g) => Body::Grid(
            g.iter()
                .map(|cells| cells.iter().map(plain).collect())
                .collect(),
        ),
    }
}
