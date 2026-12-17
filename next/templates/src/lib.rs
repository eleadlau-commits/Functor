use std::collections::HashMap;

use functor_units::{parse_def as parse, Base, Body, Level, Names, Op, Row, Span, Unit};

#[derive(Clone, Debug)]
pub enum Arg {
    Param(usize),
    Fixed(Row),
}

#[derive(Clone, Debug)]
pub struct Step {
    pub name: String,
    pub args: Option<Vec<Arg>>,
}

#[derive(Clone, Debug)]
pub struct Template {
    pub name: String,
    pub words: Option<String>,
    pub is_type: bool,
    pub params: Vec<String>,
    pub steps: Vec<Step>,
    pub line: usize,
    pub rebase: Option<Base>,
    pub drop: bool,
    me: String,
    raw: Vec<Op>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DefDiag {
    pub line: usize,
    pub message: String,
}

#[derive(Clone, Debug)]
pub enum PItem {
    Anchor(Unit),
    Hole {
        name: String,
        drop: bool,
        slots: Vec<(char, String)>,
    },
}

#[derive(Clone, Debug)]
pub struct Pattern {
    pub items: Vec<PItem>,
    pub rhs: Row,
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Bind {
    Unit(usize, bool),
    Run(usize, usize),
    Slot(usize, char),
}

#[derive(Clone, Debug)]
pub struct Match<'a> {
    pub start: usize,
    pub end: usize,
    pub binds: Vec<(String, Bind)>,
    pub rhs: &'a Row,
}

impl Match<'_> {
    pub fn shifted(&self, by: usize) -> Self {
        let binds = self
            .binds
            .iter()
            .map(|(n, b)| {
                let b = match *b {
                    Bind::Unit(i, d) => Bind::Unit(i + by, d),
                    Bind::Run(a, e) => Bind::Run(a + by, e + by),
                    Bind::Slot(i, w) => Bind::Slot(i + by, w),
                };
                (n.clone(), b)
            })
            .collect();
        Match {
            start: self.start + by,
            end: self.end + by,
            binds,
            rhs: self.rhs,
        }
    }
}

#[derive(Default)]
pub struct Defs {
    patterns: Vec<Pattern>,
    templates: HashMap<String, Template>,
    members: HashMap<String, String>,
    pub diags: Vec<DefDiag>,
    pub std_diags: Vec<DefDiag>,
    std_lines: usize,
}

pub const STD: &str = include_str!("../../std/math.fn");

#[derive(Clone, Debug)]
pub struct Eff {
    pub op: Op,
    pub source: Option<usize>,
    pub from_source: Vec<bool>,
}

const MAX_DEPTH: usize = 32;

fn hole_name(u: &Unit) -> Option<&str> {
    match &u.base {
        Base::Hole(h) if u.chain.is_empty() && !u.has_slots() => Some(h),
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Arrow {
    pub from: (usize, usize),
    pub to: (usize, usize),
    pub kind: String,
    pub above: Option<Body>,
    pub below: Option<Body>,
}

fn row_of(units: &[Unit]) -> Row {
    Row {
        units: units.to_vec(),
        span: Span::default(),
    }
}

fn key(units: &[Unit]) -> String {
    functor_units::print(&functor_units::plain(&row_of(units)))
}

impl Defs {
    pub fn arrows(&self, grid: &[Vec<Row>], args: &[Row]) -> Vec<Result<Arrow, String>> {
        let mut out = Vec::new();
        for a in args {
            for piece in a.units.split(|u| matches!(u.base, Base::Sign(',')) && !u.has_slots()) {
                if piece.is_empty() {
                    continue;
                }
                out.push(self.arrow(grid, piece));
            }
        }
        out
    }

    fn arrow(&self, grid: &[Vec<Row>], units: &[Unit]) -> Result<Arrow, String> {
        let mut found = None;
        for (i, u) in units.iter().enumerate() {
            if let (Base::Sign('-'), Some(n)) = (&u.base, units.get(i + 1)) {
                if matches!(n.base, Base::Sign('>')) && n.glued && !u.has_slots() && n.chain.is_empty() {
                    found = Some((i, i + 1, "to".to_string()));
                    break;
                }
            }
            if self.role_of(u).as_deref() == Some("rel") && u.chain.iter().all(|o| o.name != "role") {
                if let Base::Name(n) = &u.base {
                    found = Some((i, i, n.clone()));
                    break;
                }
            }
            if matches!(u.base, Base::Sign('=')) {
                found = Some((i, i, "eq".to_string()));
                break;
            }
        }
        let Some((s, e, kind)) = found else {
            return Err(format!("`{}` has no arrow, as in `A ->^f B`.", key(units)));
        };
        let from = self.cell(grid, &units[..s])?;
        let to = self.cell(grid, &units[e + 1..])?;
        let sign = &units[e];
        Ok(Arrow {
            from,
            to,
            kind,
            above: sign.sup.clone(),
            below: sign.sub.clone(),
        })
    }

    fn cell(&self, grid: &[Vec<Row>], units: &[Unit]) -> Result<(usize, usize), String> {
        if units.is_empty() {
            return Err("An arrow needs a cell on each side.".into());
        }
        if let [u] = units {
            if let Base::Number(n) = &u.base {
                if let Some((r, c)) = n.split_once('.') {
                    if let (Ok(r), Ok(c)) = (r.parse::<usize>(), c.parse::<usize>()) {
                        if r >= 1 && c >= 1 && grid.get(r - 1).is_some_and(|row| c <= row.len()) {
                            return Ok((r - 1, c - 1));
                        }
                        return Err(format!("The diagram has no cell {n}."));
                    }
                }
            }
        }
        let want = key(units);
        let hits: Vec<(usize, usize)> = grid
            .iter()
            .enumerate()
            .flat_map(|(r, row)| row.iter().enumerate().map(move |(c, cell)| (r, c, cell)))
            .filter(|(_, _, cell)| key(&cell.units) == want)
            .map(|(r, c, _)| (r, c))
            .collect();
        match hits.as_slice() {
            [one] => Ok(*one),
            [] => Err(format!("No cell holds `{want}`.")),
            _ => Err(format!("`{want}` is in more than one cell. Write its place, as in `1.2`.")),
        }
    }
}

fn join_args(args: &[Row]) -> Row {
    let mut units = Vec::new();
    for (i, r) in args.iter().enumerate() {
        if i > 0 {
            let at = args[i - 1].span.end;
            units.push(Unit::new(Base::Sign(','), Span { start: at, end: at + 1 }));
        }
        units.extend(r.units.iter().cloned());
    }
    Row {
        units,
        span: Span {
            start: args.first().map_or(0, |r| r.span.start),
            end: args.last().map_or(0, |r| r.span.end),
        },
    }
}

fn single(r: &Row) -> Option<&Unit> {
    match r.units.as_slice() {
        [u] => Some(u),
        _ => None,
    }
}

fn holes_in_row(r: &Row, out: &mut Vec<String>) {
    for u in &r.units {
        holes_in_unit(u, out);
    }
}

fn holes_in_body(b: &Body, out: &mut Vec<String>) {
    match b {
        Body::Row(r) => holes_in_row(r, out),
        Body::Grid(g) => g.iter().flatten().for_each(|r| holes_in_row(r, out)),
    }
}

fn holes_in_unit(u: &Unit, out: &mut Vec<String>) {
    match &u.base {
        Base::Hole(h) => {
            if !out.contains(h) {
                out.push(h.clone());
            }
        }
        Base::Bracket { body, .. } => holes_in_body(body, out),
        _ => {}
    }
    for op in &u.chain {
        for r in op.args.iter().flatten() {
            holes_in_row(r, out);
        }
    }
    for b in [&u.sub, &u.sup].into_iter().flatten() {
        holes_in_body(b, out);
    }
}

fn subst_row(r: &Row, map: &HashMap<String, Row>) -> Row {
    let mut units = Vec::new();
    for u in &r.units {
        if let Some(rep) = hole_name(u).and_then(|h| map.get(h)) {
            units.extend(rep.units.iter().cloned());
            continue;
        }
        let merged = match (&u.base, &u.sub, &u.sup) {
            (Base::Hole(h), None, None) => map.get(h).and_then(single).map(|b| {
                let mut m = b.clone();
                m.chain.extend(subst_unit(u, map).chain);
                m
            }),
            _ => None,
        };
        match merged {
            Some(m) => units.push(m),
            None => units.push(subst_unit(u, map)),
        }
    }
    Row {
        units,
        span: r.span,
    }
}

fn subst_body(b: &Body, map: &HashMap<String, Row>) -> Body {
    match b {
        Body::Row(r) => Body::Row(subst_row(r, map)),
        Body::Grid(g) => Body::Grid(
            g.iter()
                .map(|cells| cells.iter().map(|r| subst_row(r, map)).collect())
                .collect(),
        ),
    }
}

fn subst_unit(u: &Unit, map: &HashMap<String, Row>) -> Unit {
    let mut out = u.clone();
    if let Base::Bracket { open, close, body } = &u.base {
        out.base = Base::Bracket {
            open: *open,
            close: *close,
            body: subst_body(body, map),
        };
    }
    out.chain = u
        .chain
        .iter()
        .map(|op| Op {
            name: op.name.clone(),
            args: op
                .args
                .as_ref()
                .map(|a| a.iter().map(|r| subst_row(r, map)).collect()),
            span: op.span,
        })
        .collect();
    out.sub = u.sub.as_ref().map(|b| subst_body(b, map));
    out.sup = u.sup.as_ref().map(|b| subst_body(b, map));
    out
}

pub fn respan_row(r: &Row, s: Span) -> Row {
    Row {
        units: r.units.iter().map(|u| respan_unit(u, s)).collect(),
        span: s,
    }
}

fn respan_body(b: &Body, s: Span) -> Body {
    match b {
        Body::Row(r) => Body::Row(respan_row(r, s)),
        Body::Grid(g) => Body::Grid(
            g.iter()
                .map(|cells| cells.iter().map(|r| respan_row(r, s)).collect())
                .collect(),
        ),
    }
}

fn respan_unit(u: &Unit, s: Span) -> Unit {
    Unit {
        base: match &u.base {
            Base::Bracket { open, close, body } => Base::Bracket {
                open: *open,
                close: *close,
                body: respan_body(body, s),
            },
            b => b.clone(),
        },
        chain: u
            .chain
            .iter()
            .map(|op| Op {
                name: op.name.clone(),
                args: op
                    .args
                    .as_ref()
                    .map(|a| a.iter().map(|r| respan_row(r, s)).collect()),
                span: s,
            })
            .collect(),
        sub: u.sub.as_ref().map(|b| respan_body(b, s)),
        sup: u.sup.as_ref().map(|b| respan_body(b, s)),
        glued: u.glued,
        span: s,
    }
}

fn hole_row(name: &str) -> Row {
    Row {
        units: vec![Unit::new(Base::Hole(name.to_string()), Span::default())],
        span: Span::default(),
    }
}

fn split_eq(line: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    let mut quote = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quote = !quote,
            '(' | '[' | '{' if !quote => depth += 1,
            ')' | ']' | '}' if !quote => depth -= 1,
            '=' if !quote
                && depth == 0
                && (line[..i].ends_with(' ') || i == 0)
                && line[i + 1..].starts_with(' ') =>
            {
                return Some((&line[..i], &line[i + 1..]))
            }
            _ => {}
        }
    }
    None
}

fn is_word(s: &str) -> bool {
    !s.is_empty()
        && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && s.starts_with(|c: char| c.is_ascii_alphabetic())
}

impl Defs {
    pub fn empty() -> Self {
        Defs::default()
    }

    pub fn parse(text: &str, names: &Names) -> Self {
        Self::build(text, 0, names)
    }

    pub fn with_std(user: &str, names: &Names) -> Self {
        let std = STD.trim_end();
        let std_lines = std.lines().count();
        let mut d = Self::build(&format!("{std}\n{user}"), std_lines, names);
        let all = std::mem::take(&mut d.diags);
        for mut x in all {
            if x.line < std_lines {
                d.std_diags.push(x);
            } else {
                x.line -= std_lines;
                d.diags.push(x);
            }
        }
        d
    }

    pub fn member_names(text: &str) -> Vec<String> {
        let mut v = Vec::new();
        for line in text.lines().map(str::trim) {
            if let Some(rest) = line.strip_prefix("sym ") {
                let w: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphabetic())
                    .collect();
                if w.len() > 1 && rest[w.len()..].starts_with(['?', '_']) {
                    v.push(w);
                }
                continue;
            }
            if line.starts_with("type ") {
                continue;
            }
            if let Some((_, list)) = line.split_once(':') {
                v.extend(
                    list.split(',')
                        .map(str::trim)
                        .filter(|m| is_word(m))
                        .map(String::from),
                );
            }
        }
        v
    }

    fn build(text: &str, std_lines: usize, names: &Names) -> Self {
        let mut d = Defs::empty();
        d.std_lines = std_lines;
        let mut member_line: HashMap<String, usize> = HashMap::new();
        let mut member_lines = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let t = line.trim();
            if t.is_empty() {
                continue;
            }
            let r = if let Some(rest) = t.strip_prefix("sym ") {
                d.sym_line(rest, n, names)
            } else if let Some(rest) = t.strip_prefix("type ") {
                d.type_line(rest, n, names)
            } else if let Some((name, list)) = t.split_once(':') {
                member_lines.push((n, name.trim().to_string(), list.to_string()));
                Ok(())
            } else {
                Err("A definition line starts with `sym` or `type`, or is `type: members`.".into())
            };
            if let Err(message) = r {
                d.diags.push(DefDiag { line: n, message });
            }
        }
        let names_list: Vec<String> = d.templates.keys().cloned().collect();
        for name in names_list {
            let mut stack = Vec::new();
            if let Err(message) = d.compile(&name, &mut stack) {
                let line = d.templates[&name].line;
                d.diags.push(DefDiag { line, message });
                d.templates.remove(&name);
            }
        }
        for (n, ty, list) in member_lines {
            match d.templates.get(&ty) {
                Some(t) if t.is_type => {
                    for m in list.split(',').map(str::trim).filter(|m| !m.is_empty()) {
                        if !is_word(m) {
                            d.diags.push(DefDiag {
                                line: n,
                                message: format!("`{m}` is not a name or a letter."),
                            });
                        } else if let Some(old) = d
                            .members
                            .get(m)
                            .filter(|_| !(member_line[m] < std_lines && n >= std_lines))
                        {
                            d.diags.push(DefDiag {
                                line: n,
                                message: format!("`{m}` is already a member of `{old}`."),
                            });
                        } else {
                            d.members.insert(m.to_string(), ty.clone());
                            member_line.insert(m.to_string(), n);
                        }
                    }
                }
                Some(_) => d.diags.push(DefDiag {
                    line: n,
                    message: format!("`{ty}` is a sym, not a type. Only a type has members."),
                }),
                None => d.diags.push(DefDiag {
                    line: n,
                    message: format!("There is no type `{ty}`."),
                }),
            }
        }
        d.diags.sort_by_key(|x| x.line);
        d
    }

    fn body(&self, rhs: &str, me: &str, names: &Names) -> Result<(Option<Base>, Vec<Op>), String> {
        let p = parse(rhs.trim(), names);
        if let Some(e) = p.diags.iter().find(|d| d.level == Level::Error) {
            return Err(format!("Right side: {}", e.text));
        }
        let [u] = p.row.units.as_slice() else {
            return Err(format!(
                "The right side must be one unit that starts with `?{me}`."
            ));
        };
        if u.has_slots() {
            return Err("The right side of an operation template takes no scripts.".into());
        }
        match &u.base {
            Base::Hole(h) if h == me => Ok((None, u.chain.clone())),
            Base::Hole(h) => Err(format!(
                "The right side must start with `?{me}` or a glyph such as `nil`, not `?{h}`."
            )),
            Base::Nil | Base::Name(_) | Base::Letter(_) | Base::Sign(_) | Base::Number(_)
                if !me.is_empty() =>
            {
                Ok((Some(u.base.clone()), u.chain.clone()))
            }
            _ => Err(format!(
                "The right side must start with `?{me}` and add operations to it."
            )),
        }
    }

    fn sym_line(&mut self, rest: &str, n: usize, names: &Names) -> Result<(), String> {
        let (lhs, rhs) = split_eq(rest).ok_or("A sym line needs `=`.")?;
        let p = parse(lhs.trim(), names);
        let pattern_help = "An operation template is `?a.name` or `?a.name(?b, …)`.";
        let dropped = match p.row.units.as_slice() {
            [h, b]
                if matches!(&h.base, Base::Hole(x) if x.is_empty())
                    && h.chain.is_empty()
                    && !h.has_slots()
                    && b.glued
                    && !b.has_slots()
                    && b.chain.len() == 1 =>
            {
                match &b.base {
                    Base::Bracket {
                        open: '(',
                        body: Body::Row(r),
                        ..
                    } => single(r)
                        .and_then(|x| match &x.base {
                            Base::Letter(c) if x.chain.is_empty() && !x.has_slots() => {
                                Some(c.to_string())
                            }
                            _ => None,
                        })
                        .map(|m| (m, &b.chain[0])),
                    _ => None,
                }
            }
            _ => None,
        };
        let is_op = matches!(p.row.units.as_slice(), [u] if matches!(u.base, Base::Hole(_)) && u.chain.len() == 1 && !u.has_slots());
        if !is_op && dropped.is_none() {
            return self.pattern_line(&p.row, rhs, n, names);
        }
        let drop = dropped.is_some();
        let (me, op) = match dropped {
            Some((m, op)) => (m, op),
            None => {
                let u = &p.row.units[0];
                let (Base::Hole(me), [op], false) = (&u.base, u.chain.as_slice(), u.has_slots())
                else {
                    return Err(pattern_help.into());
                };
                (me.clone(), op)
            }
        };
        let me = &me;
        let mut params = Vec::new();
        for r in op.args.iter().flatten() {
            let h = single(r).and_then(hole_name).ok_or(pattern_help)?;
            if h == me || params.iter().any(|p| p == h) {
                return Err(format!("The hole `?{h}` is used twice on the left."));
            }
            params.push(h.to_string());
        }
        let (rebase, raw) = self.body(rhs, me, names)?;
        let mut used = Vec::new();
        for op in &raw {
            for r in op.args.iter().flatten() {
                holes_in_row(r, &mut used);
            }
        }
        if let Some(h) = used.iter().find(|h| *h != me && !params.contains(h)) {
            return Err(format!("`?{h}` is on the right but not on the left."));
        }
        self.add(Template {
            name: op.name.clone(),
            words: None,
            is_type: false,
            params,
            steps: Vec::new(),
            line: n,
            rebase,
            drop,
            me: me.clone(),
            raw,
        })
    }

    fn pattern_line(
        &mut self,
        lhs: &Row,
        rhs: &str,
        n: usize,
        names: &Names,
    ) -> Result<(), String> {
        let mut items = Vec::new();
        let units = &lhs.units;
        let mut i = 0;
        while i < units.len() {
            let u = &units[i];
            if let Base::Hole(h) = &u.base {
                if !u.chain.is_empty() {
                    return Err(format!("The hole `?{h}` on the left takes no operations."));
                }
                let mut slots = Vec::new();
                for (b, which) in [(&u.sub, '_'), (&u.sup, '^')] {
                    if let Some(b) = b {
                        match b {
                            Body::Row(r) if single(r).and_then(hole_name).is_some() => slots
                                .push((which, single(r).and_then(hole_name).unwrap().to_string())),
                            _ => {
                                return Err(format!(
                                "A script on the hole `?{h}` must be one hole, such as `?{h}^?n`."
                            ))
                            }
                        }
                    }
                }
                if h.is_empty() {
                    let next = units.get(i + 1).filter(|b| b.glued);
                    let inner = next.and_then(|b| match &b.base {
                        Base::Bracket {
                            open: '(',
                            body: Body::Row(r),
                            ..
                        } if b.chain.is_empty() && !b.has_slots() => match r.units.as_slice() {
                            [Unit {
                                base: Base::Letter(c),
                                ..
                            }] => Some(c.to_string()),
                            _ => None,
                        },
                        _ => None,
                    });
                    let Some(name) = inner else {
                        return Err("A bare `?` is only for types. In a pattern, write `?a`, or `?(a)` to drop brackets.".into());
                    };
                    if !slots.is_empty() {
                        return Err("`?(a)` takes no scripts.".into());
                    }
                    items.push(PItem::Hole {
                        name,
                        drop: true,
                        slots,
                    });
                    i += 2;
                    continue;
                }
                items.push(PItem::Hole {
                    name: h.clone(),
                    drop: false,
                    slots,
                });
            } else {
                for b in [&u.sub, &u.sup].into_iter().flatten() {
                    let mut hs = Vec::new();
                    holes_in_body(b, &mut hs);
                    let one = matches!(b, Body::Row(r) if single(r).and_then(hole_name).is_some());
                    if !hs.is_empty() && !one {
                        return Err("A hole in a script of the pattern must be the whole script, such as `d^?n`.".into());
                    }
                }
                let mut hs = Vec::new();
                for op in &u.chain {
                    for r in op.args.iter().flatten() {
                        holes_in_row(r, &mut hs);
                    }
                }
                if let Base::Bracket { body, .. } = &u.base {
                    holes_in_body(body, &mut hs);
                }
                if !hs.is_empty() {
                    return Err(
                        "A hole on the left can stand alone or be a whole script, nothing else."
                            .into(),
                    );
                }
                items.push(PItem::Anchor(
                    functor_units::plain(&Row {
                        units: vec![u.clone()],
                        span: Span::default(),
                    })
                    .units
                    .remove(0),
                ));
            }
            i += 1;
        }
        if !items.iter().any(|x| matches!(x, PItem::Anchor(_))) {
            return Err("A pattern needs at least one fixed sign or name, such as `/`.".into());
        }
        let mut left = Vec::new();
        holes_in_row(lhs, &mut left);
        for x in &items {
            if let PItem::Hole { name, .. } = x {
                if !left.contains(name) {
                    left.push(name.clone());
                }
            }
        }
        let p = parse(rhs.trim(), names);
        if let Some(e) = p.diags.iter().find(|d| d.level == Level::Error) {
            return Err(format!("Right side: {}", e.text));
        }
        let mut used = Vec::new();
        holes_in_row(&p.row, &mut used);
        if let Some(h) = used.iter().find(|h| !left.contains(h)) {
            return Err(format!("`?{h}` is on the right but not on the left."));
        }
        self.patterns.push(Pattern {
            items,
            rhs: p.row,
            line: n,
        });
        Ok(())
    }

    pub fn match_row<'a>(&'a self, units: &[Unit]) -> Vec<Match<'a>> {
        let mut out = Vec::new();
        if self.patterns.is_empty() {
            return out;
        }
        let stops: Vec<bool> = units.iter().map(|u| self.is_stop(u)).collect();
        let mut i = 0;
        while i < units.len() {
            let mut best: Option<(Match, usize)> = None;
            for p in &self.patterns {
                if let Some(m) = try_match(p, units, i, &stops) {
                    let fixed = p
                        .items
                        .iter()
                        .filter(|x| matches!(x, PItem::Anchor(_)))
                        .count();
                    if best
                        .as_ref()
                        .is_none_or(|(b, bf)| (m.end, fixed) > (b.end, *bf))
                    {
                        best = Some((m, fixed));
                    }
                }
            }
            let best = best.map(|(m, _)| m);
            match best {
                Some(m) if m.end > i => {
                    i = m.end;
                    out.push(m);
                }
                _ => i += 1,
            }
        }
        out
    }

    fn type_line(&mut self, rest: &str, n: usize, names: &Names) -> Result<(), String> {
        let (lhs, rhs) = split_eq(rest).ok_or("A type line needs `=`.")?;
        let lhs = lhs.trim();
        let (name, words) = match lhs.split_once('"') {
            Some((name, w)) => {
                let w = w.strip_suffix('"').ok_or("Close the words with `\"`.")?;
                (name.trim(), Some(w.to_string()))
            }
            None => (lhs, None),
        };
        if !is_word(name) {
            return Err(format!("`{name}` is not a good type name."));
        }
        let (_, raw) = self.body(rhs, "", names)?;
        let mut params = Vec::new();
        for op in &raw {
            for r in op.args.iter().flatten() {
                holes_in_row(r, &mut params);
            }
        }
        params.retain(|h| !h.is_empty());
        self.add(Template {
            name: name.to_string(),
            words,
            is_type: true,
            params,
            steps: Vec::new(),
            line: n,
            rebase: None,
            drop: false,
            me: String::new(),
            raw,
        })
    }

    fn add(&mut self, t: Template) -> Result<(), String> {
        if let Some(old) = self.templates.get(&t.name) {
            if old.line < self.std_lines && t.line >= self.std_lines {
                self.templates.remove(&t.name);
            } else {
                return Err(format!(
                    "`{}` is already defined on line {}.",
                    t.name,
                    old.line + 1
                        - if old.line >= self.std_lines {
                            self.std_lines
                        } else {
                            0
                        }
                ));
            }
        }
        if is_primitive(&t.name) {
            return Err(format!("`{}` is a primitive. Pick another name.", t.name));
        }
        self.templates.insert(t.name.clone(), t);
        Ok(())
    }

    fn compile(&mut self, name: &str, stack: &mut Vec<String>) -> Result<(), String> {
        if stack.iter().any(|s| s == name) {
            stack.push(name.to_string());
            return Err(format!(
                "A template cannot use itself: {}.",
                stack.join(" → ")
            ));
        }
        if stack.len() > MAX_DEPTH {
            return Err("Templates are nested too deep.".into());
        }
        let t = self.templates[name].clone();
        if !t.steps.is_empty() || t.raw.is_empty() {
            return Ok(());
        }
        stack.push(name.to_string());
        let mut params = t.params.clone();
        let mut steps = Vec::new();
        for op in &t.raw {
            let args: Option<Vec<Row>> = op.args.clone();
            if self.templates.contains_key(&op.name) {
                self.compile(&op.name, stack)?;
                let inner = self.templates[&op.name].clone();
                if inner.rebase.is_some() {
                    return Err(format!("`{}` starts with a glyph, so it can only be used directly, such as `1.{}(2)`.", inner.name, inner.name));
                }
                let mut map: HashMap<String, Row> = HashMap::new();
                for (k, p) in inner.params.iter().enumerate() {
                    let row = match args.as_ref().and_then(|a| a.get(k)) {
                        Some(r) => r.clone(),
                        None => {
                            if !params.contains(p) {
                                params.push(p.clone());
                            }
                            hole_row(p)
                        }
                    };
                    map.insert(p.clone(), row);
                }
                for st in &inner.steps {
                    let args = st.args.as_ref().map(|a| {
                        a.iter()
                            .map(|arg| {
                                let row = match arg {
                                    Arg::Param(k) => map[&inner.params[*k]].clone(),
                                    Arg::Fixed(r) => subst_row(r, &map),
                                };
                                to_arg(&row, &params)
                            })
                            .collect()
                    });
                    steps.push(Step {
                        name: st.name.clone(),
                        args,
                    });
                }
            } else {
                steps.push(Step {
                    name: op.name.clone(),
                    args: args.map(|a| a.iter().map(|r| to_arg(r, &params)).collect()),
                });
            }
        }
        stack.pop();
        let t = self.templates.get_mut(name).unwrap();
        t.steps = steps;
        t.params = params;
        Ok(())
    }

    pub fn get(&self, name: &str) -> Option<&Template> {
        self.templates.get(name)
    }

    pub fn type_of(&self, base: &Base) -> Option<&Template> {
        let key = match base {
            Base::Name(n) => n.clone(),
            Base::Letter(c) => c.to_string(),
            _ => return None,
        };
        self.templates.get(self.members.get(&key)?)
    }

    pub fn is_empty(&self) -> bool {
        self.templates.is_empty()
    }

    pub fn apply(
        &self,
        t: &Template,
        args: Option<&Vec<Row>>,
        span: Span,
        source: Option<usize>,
    ) -> Vec<Eff> {
        self.apply_with(t, args, span, source, None, false)
    }

    fn apply_with(
        &self,
        t: &Template,
        args: Option<&Vec<Row>>,
        span: Span,
        source: Option<usize>,
        me: Option<Row>,
        keep_next: bool,
    ) -> Vec<Eff> {
        let mut map: HashMap<String, Row> = HashMap::new();
        if let Some(r) = me {
            map.insert(t.me.clone(), r);
        }
        let next = next_step(t);
        let mut missing: Vec<String> = Vec::new();
        for (k, p) in t.params.iter().enumerate() {
            let row = match args.and_then(|a| a.get(k)) {
                Some(r) => r.clone(),
                None => {
                    missing.push(p.clone());
                    respan_row(&hole_row(p), span)
                }
            };
            map.insert(p.clone(), row);
        }
        let empty = |st: &Step| {
            st.args.iter().flatten().any(|a| match a {
                Arg::Param(k) => missing.contains(&t.params[*k]),
                Arg::Fixed(r) => {
                    let mut hs = Vec::new();
                    holes_in_row(r, &mut hs);
                    hs.iter().any(|h| missing.contains(h))
                }
            })
        };
        t.steps
            .iter()
            .enumerate()
            .filter(|(i, st)| {
                if Some(*i) == next {
                    keep_next
                } else {
                    !empty(st)
                }
            })
            .map(|(_, st)| {
                let mut from = Vec::new();
                let args = st.args.as_ref().map(|a| {
                    a.iter()
                        .map(|arg| match arg {
                            Arg::Param(k) => {
                                let given = args.and_then(|g| g.get(*k)).is_some();
                                from.push(given);
                                map[&t.params[*k]].clone()
                            }
                            Arg::Fixed(r) => {
                                from.push(false);
                                respan_row(&subst_row(r, &map), span)
                            }
                        })
                        .collect()
                });
                Eff {
                    op: Op {
                        name: st.name.clone(),
                        args,
                        span,
                    },
                    source,
                    from_source: from,
                }
            })
            .collect()
    }

    pub fn effective(&self, u: &Unit) -> Vec<Eff> {
        self.effective_ctx(u, false)
    }

    pub fn drops_brackets(&self, u: &Unit) -> bool {
        matches!(
            &u.base,
            Base::Bracket {
                open: '(',
                body: Body::Row(_),
                ..
            }
        ) && !u.chain.is_empty()
    }

    fn base_pairs(&self, units: &[Unit]) -> Vec<usize> {
        (0..units.len())
            .filter(|&i| {
                let u = &units[i];
                let Base::Bracket {
                    open: '(',
                    body: Body::Row(r),
                    ..
                } = &u.base
                else {
                    return false;
                };
                let joins = i > 0
                    && u.glued
                    && matches!(
                        units[i - 1].base,
                        Base::Name(_) | Base::Letter(_) | Base::Number(_)
                    );
                !u.chain.is_empty()
                    && !joins
                    && single(r).is_some_and(|x| {
                        !x.has_slots()
                            && matches!(
                                x.base,
                                Base::Name(_) | Base::Letter(_) | Base::Sign(_) | Base::Nil | Base::Text(_)
                            )
                    })
            })
            .collect()
    }

    pub fn rebase(&self, u: &Unit) -> Option<&Base> {
        self.templates.get(&u.chain.first()?.name)?.rebase.as_ref()
    }

    pub fn takes_next(&self, u: &Unit) -> bool {
        let member = self
            .type_of(&u.base)
            .filter(|t| !u.chain.iter().any(|o| o.name == t.name));
        member
            .into_iter()
            .chain(u.chain.iter().filter_map(|o| self.templates.get(&o.name)))
            .any(|t| next_step(t).is_some())
    }

    pub fn effective_ctx(&self, u: &Unit, keep_next: bool) -> Vec<Eff> {
        let mut out = Vec::new();
        let member = self.type_of(&u.base);
        let fill = member.and_then(|t| u.chain.iter().position(|o| o.name == t.name));
        if let Some(t) = member {
            let (args, span) = match fill {
                Some(k) => (u.chain[k].args.as_ref(), u.chain[k].span),
                None => (None, u.span),
            };
            out.extend(self.apply_with(t, args, span, fill, None, keep_next));
        }
        let typed = out.len();
        for (k, op) in u.chain.iter().enumerate() {
            if Some(k) == fill {
                continue;
            }
            let given = op.args.as_ref().map_or(0, |a| a.len());
            let fits = |t: &&Template| {
                if t.is_type {
                    given <= t.params.len() - usize::from(next_step(t).is_some())
                } else {
                    given == t.params.len() || (t.params.len() == 1 && given > 1)
                }
            };
            match self.templates.get(&op.name).filter(fits) {
                Some(t) => {
                    let joined = (!t.is_type && t.params.len() == 1 && given > 1)
                        .then(|| vec![join_args(op.args.as_ref().unwrap())]);
                    let me = (k == 0 && t.rebase.is_some()).then(|| Row {
                        units: vec![Unit::new(u.base.clone(), u.span)],
                        span: u.span,
                    });
                    out.extend(self.apply_with(
                        t,
                        joined.as_ref().or(op.args.as_ref()),
                        op.span,
                        Some(k),
                        me,
                        keep_next,
                    ))
                }
                None => out.push(Eff {
                    op: op.clone(),
                    source: Some(k),
                    from_source: vec![true; op.args.as_ref().map_or(0, |a| a.len())],
                }),
            }
        }
        let lead = out[typed..]
            .iter()
            .take_while(|e| is_glyph_step(&e.op.name))
            .count();
        out[..typed + lead].rotate_left(typed);
        out
    }

    pub fn expand_unit(&self, u: &Unit) -> Unit {
        Unit {
            base: self.rebase(u).cloned().unwrap_or_else(|| u.base.clone()),
            chain: self.effective(u).into_iter().map(|e| e.op).collect(),
            ..u.clone()
        }
    }

    pub fn expand_row(&self, row: &Row) -> Row {
        let mut units = Vec::new();
        let mut i = 0;
        while i < row.units.len() {
            let (u, j) = self.take(&row.units, i);
            units.push(u);
            i = j;
        }
        Row {
            units,
            span: row.span,
        }
    }

    fn take(&self, units: &[Unit], i: usize) -> (Unit, usize) {
        let u = &units[i];
        if !self.input_bracket(units, i) {
            return (self.expand_unit(u), i + 1);
        }
        let mut e = Unit {
            base: self.rebase(u).cloned().unwrap_or_else(|| u.base.clone()),
            chain: self
                .effective_ctx(u, true)
                .into_iter()
                .map(|e| e.op)
                .collect(),
            ..u.clone()
        };
        let Base::Bracket {
            body: Body::Row(inner),
            ..
        } = &units[i + 1].base
        else {
            return (e, i + 1);
        };
        let run = self.expand_row(inner).units;
        let j = i + 2;
        let span = inner.span;
        for op in e.chain.iter_mut() {
            if is_next_attach(op) {
                if let Some(a) = op.args.as_mut() {
                    a[1] = Row {
                        units: run.clone(),
                        span,
                    };
                }
            }
        }
        (e, j)
    }

    pub fn input_bracket(&self, units: &[Unit], i: usize) -> bool {
        self.takes_next(&units[i])
            && units.get(i + 1).is_some_and(|b| {
                b.glued
                    && matches!(
                        b.base,
                        Base::Bracket {
                            open: '(',
                            body: Body::Row(_),
                            ..
                        }
                    )
            })
    }

    pub fn run_start(&self, units: &[Unit], end: usize) -> (usize, usize) {
        let ms = self.match_row(&units[..end]);
        let mut i = end;
        let mut items = 0;
        while i > 0 {
            if let Some(m) = ms.iter().find(|m| m.end == i) {
                items += m.end - m.start;
                i = m.start;
                continue;
            }
            if self.is_stop(&units[i - 1]) {
                break;
            }
            i -= if i >= 2 && is_call(units, i - 2) {
                2
            } else {
                1
            };
            items += 1;
        }
        (i, items)
    }

    pub fn lint(&self, row: &Row) -> Vec<(Span, Level, String)> {
        let mut out = Vec::new();
        self.lint_row(row, &mut out, 0);
        out
    }

    fn lint_row(&self, row: &Row, out: &mut Vec<(Span, Level, String)>, depth: usize) {
        let units = &row.units;
        let loose = |k: usize| {
            units.get(k).is_some_and(|u| {
                !matches!(u.base, Base::Sign(_)) && !self.is_stop(u) && !self.takes_next(u)
            })
        };
        for i in 0..units.len() {
            if self.takes_next(&units[i]) && !self.input_bracket(units, i) {
                out.push((
                    units[i].span,
                    Level::Info,
                    "This is the name only. To apply the function, put its input in brackets with no space before them, as in `sin(x)`.".into(),
                ));
            }
        }
        if depth < 16 {
            for m in self.match_row(units) {
                let one = m.binds.iter().any(|(_, b)| matches!(b, Bind::Unit(..)));
                if one && ((m.start > 0 && loose(m.start - 1)) || loose(m.end)) {
                    out.push((
                        Span { start: units[m.start].span.start, end: units[m.end - 1].span.end },
                        Level::Warning,
                        "A hole takes one unit, so the units next to it are not part of it. Use brackets, as in `(2 x)/3`.".into(),
                    ));
                }
            }
        }
        for u in units {
            for op in &u.chain {
                let given = op.args.as_ref().map_or(0, |a| a.len());
                if let Some(t) = self.templates.get(&op.name) {
                    if !t.is_type && !t.params.is_empty() && given != t.params.len() && !(t.params.len() == 1 && given > 1) {
                        out.push((
                            op.span,
                            Level::Error,
                            format!(
                                "`.{}` takes {} input(s), as in `x.{}({})`.",
                                op.name,
                                t.params.len(),
                                op.name,
                                vec!["…"; t.params.len()].join(", ")
                            ),
                        ));
                    }
                }
            }
            let mut bodies: Vec<&Body> = Vec::new();
            if let Base::Bracket { body, .. } = &u.base {
                bodies.push(body);
            }
            bodies.extend(u.sub.iter());
            bodies.extend(u.sup.iter());
            for b in bodies {
                match b {
                    Body::Row(r) => self.lint_row(r, out, depth + 1),
                    Body::Grid(g) => g
                        .iter()
                        .flatten()
                        .for_each(|r| self.lint_row(r, out, depth + 1)),
                }
            }
            for r in u.chain.iter().filter_map(|o| o.args.as_ref()).flatten() {
                self.lint_row(r, out, depth + 1);
            }
        }
    }

    fn loose_brackets(&self, units: &[Unit]) -> Vec<usize> {
        let mut out = Vec::new();
        for m in self.match_row(units) {
            for (_, b) in &m.binds {
                if let Bind::Unit(i, true) = *b {
                    if let Base::Bracket {
                        open: '(',
                        body: Body::Row(r),
                        ..
                    } = &units[i].base
                    {
                        let n = r.units.len();
                        let joins = i > 0
                            && units[i].glued
                            && matches!(
                                units[i - 1].base,
                                Base::Name(_) | Base::Letter(_) | Base::Number(_)
                            );
                        if !joins
                            && units[i].chain.is_empty()
                            && !units[i].has_slots()
                            && (n == 1 || (n == 2 && is_call(&r.units, 0)))
                        {
                            out.push(i);
                        }
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    pub fn redundant_brackets(&self, row: &Row) -> Vec<(Span, Span)> {
        let mut out = Vec::new();
        self.redundant_in(row, &mut out, 0);
        out
    }

    fn redundant_in(&self, row: &Row, out: &mut Vec<(Span, Span)>, depth: usize) {
        if depth > 16 {
            return;
        }
        for i in self.loose_brackets(&row.units) {
            out.push((row.units[i].span, row.units[i].span));
        }
        for i in self.base_pairs(&row.units) {
            let u = &row.units[i];
            out.push((
                u.span,
                Span {
                    start: u.span.start,
                    end: u.chain[0].span.start,
                },
            ));
        }
        for u in &row.units {
            let mut bodies: Vec<&Body> = Vec::new();
            if let Base::Bracket { body, .. } = &u.base {
                bodies.push(body);
            }
            bodies.extend(u.sub.iter());
            bodies.extend(u.sup.iter());
            for b in bodies {
                match b {
                    Body::Row(r) => self.redundant_in(r, out, depth + 1),
                    Body::Grid(g) => g
                        .iter()
                        .flatten()
                        .for_each(|r| self.redundant_in(r, out, depth + 1)),
                }
            }
            for r in u.chain.iter().filter_map(|o| o.args.as_ref()).flatten() {
                self.redundant_in(r, out, depth + 1);
            }
        }
    }

    pub fn canonical(&self, row: &Row) -> Row {
        self.canon_row(row, 0)
    }

    fn canon_body(&self, b: &Body, depth: usize) -> Body {
        match b {
            Body::Row(r) => Body::Row(self.canon_row(r, depth + 1)),
            Body::Grid(g) => Body::Grid(
                g.iter()
                    .map(|r| r.iter().map(|c| self.canon_row(c, depth + 1)).collect())
                    .collect(),
            ),
        }
    }

    fn canon_unit(&self, u: &Unit, depth: usize) -> Unit {
        let mut u = u.clone();
        if let Base::Bracket { body, .. } = &mut u.base {
            *body = self.canon_body(body, depth);
        }
        u.sub = u.sub.as_ref().map(|b| self.canon_body(b, depth));
        u.sup = u.sup.as_ref().map(|b| self.canon_body(b, depth));
        for op in u.chain.iter_mut() {
            if let Some(a) = op.args.as_mut() {
                for r in a.iter_mut() {
                    *r = self.canon_row(r, depth + 1);
                }
            }
        }
        u
    }

    fn canon_row(&self, row: &Row, depth: usize) -> Row {
        let mut units: Vec<Unit> = row
            .units
            .iter()
            .map(|u| self.canon_unit(u, depth))
            .collect();
        if depth < 16 {
            let mut runs: Vec<(usize, usize)> = self
                .match_row(&units)
                .iter()
                .flat_map(|m| {
                    m.binds.iter().filter_map(|(_, b)| match *b {
                        Bind::Run(s, e) => Some((s, e)),
                        _ => None,
                    })
                })
                .collect();
            runs.sort_by_key(|b| std::cmp::Reverse(b.0));
            for (s, e) in runs {
                if e == s + 2 && is_call(&units, s) {
                    units[s + 1].glued = true;
                } else {
                    wrap(&mut units, s, e);
                    if s > 0 && matches!(units[s - 1].base, Base::Name(_) | Base::Letter(_)) {
                        units[s].glued = true;
                    }
                    units[s] = self.canon_unit(&units[s], depth);
                }
            }
        }
        if depth < 16 {
            for i in self.loose_brackets(&units).into_iter().rev() {
                let glued = units[i].glued;
                if let Base::Bracket {
                    body: Body::Row(r), ..
                } = units[i].base.clone()
                {
                    let mut inner = r.units;
                    inner[0].glued = glued;
                    units.splice(i..i + 1, inner);
                }
            }
        }
        if depth < 16 {
            for i in self.loose_brackets(&units).into_iter().rev() {
                let glued = units[i].glued;
                if let Base::Bracket {
                    body: Body::Row(r), ..
                } = units[i].base.clone()
                {
                    let mut inner = r.units;
                    inner[0].glued = glued;
                    units.splice(i..i + 1, inner);
                }
            }
            for i in self.base_pairs(&units) {
                let outer = units[i].clone();
                if let Base::Bracket {
                    body: Body::Row(r), ..
                } = &outer.base
                {
                    let mut inner = r.units[0].clone();
                    inner.chain.extend(outer.chain.iter().cloned());
                    inner.sub = outer.sub.clone();
                    inner.sup = outer.sup.clone();
                    inner.glued = outer.glued;
                    inner.span = outer.span;
                    units[i] = inner;
                }
            }
        }
        for i in 1..units.len() {
            let (p, u) = (&units[i - 1], &units[i]);
            let call = matches!(u.base, Base::Bracket { open: '(', .. })
                && matches!(p.base, Base::Name(_) | Base::Letter(_));
            let coef = matches!(p.base, Base::Number(_))
                && matches!(u.base, Base::Name(_) | Base::Letter(_));
            if u.glued
                && !call
                && !coef
                && !matches!(p.base, Base::Sign(_))
                && !matches!(u.base, Base::Sign(_))
            {
                units[i].glued = false;
            }
        }
        Row {
            units,
            span: row.span,
        }
    }

    pub fn role_of(&self, u: &Unit) -> Option<String> {
        if self.type_of(&u.base).is_none() && u.chain.is_empty() {
            return None;
        }
        self.effective(u).iter().rev().find_map(|e| {
            if e.op.name != "role" {
                return None;
            }
            e.op.args
                .as_ref()
                .and_then(|a| a.first())
                .and_then(single)
                .and_then(|x| match &x.base {
                    Base::Word(w) | Base::Name(w) => Some(w.clone()),
                    _ => None,
                })
        })
    }

    pub fn limits_under(&self, u: &Unit) -> bool {
        if self.type_of(&u.base).is_none() && u.chain.is_empty() {
            return false;
        }
        let word = |r: Option<&Row>| {
            r.and_then(single).and_then(|x| match &x.base {
                Base::Word(w) | Base::Name(w) => Some(w.clone()),
                _ => None,
            })
        };
        self.effective(u)
            .iter()
            .rev()
            .find(|e| e.op.name == "role")
            .and_then(|e| e.op.args.as_ref())
            .is_some_and(|a| {
                word(a.first()).as_deref() == Some("large") && word(a.get(1)).as_deref() != Some("side")
            })
    }

    pub fn is_stop(&self, u: &Unit) -> bool {
        match self.role_of(u).as_deref() {
            Some(r) => matches!(r, "bin" | "rel" | "punct" | "large"),
            None => is_operator(u),
        }
    }
}

fn is_operator(u: &Unit) -> bool {
    match &u.base {
        Base::Sign(c) => matches!(c, '+' | '-' | '=' | '<' | '>' | ',' | ';' | ':' | '/'),
        _ => false,
    }
}

fn wrap(units: &mut Vec<Unit>, s: usize, e: usize) {
    let span = Span {
        start: units[s].span.start,
        end: units[e - 1].span.end,
    };
    let glued = units[s].glued;
    let inner: Vec<Unit> = units.drain(s..e).collect();
    let mut b = Unit::new(
        Base::Bracket {
            open: '(',
            close: ')',
            body: Body::Row(Row { units: inner, span }),
        },
        span,
    );
    b.glued = glued;
    units.insert(s, b);
}

fn is_call(units: &[Unit], j: usize) -> bool {
    let u = &units[j];
    matches!(u.base, Base::Letter(_) | Base::Name(_))
        && u.chain.is_empty()
        && !u.has_slots()
        && units
            .get(j + 1)
            .is_some_and(|b| b.glued && matches!(b.base, Base::Bracket { open: '(', .. }))
}

pub fn is_next_attach(op: &Op) -> bool {
    op.name == "attach"
        && op
            .args
            .as_ref()
            .and_then(|a| a.first())
            .and_then(single)
            .is_some_and(|u| matches!(&u.base, Base::Word(w) | Base::Name(w) if w == "next"))
}

fn next_step(t: &Template) -> Option<usize> {
    t.steps.iter().position(|st| {
        st.name == "attach"
            && matches!(st.args.as_deref(), Some([Arg::Fixed(r), Arg::Param(_), ..]) if single(r).is_some_and(|u| matches!(&u.base, Base::Word(w) | Base::Name(w) if w == "next")))
    })
}

fn to_arg(r: &Row, params: &[String]) -> Arg {
    match single(r)
        .and_then(hole_name)
        .and_then(|h| params.iter().position(|p| p == h))
    {
        Some(k) => Arg::Param(k),
        None => Arg::Fixed(r.clone()),
    }
}

fn is_glyph_step(name: &str) -> bool {
    matches!(name, "alphabet" | "deform" | "join" | "clip" | "fill")
}

pub fn is_primitive(name: &str) -> bool {
    matches!(
        name,
        "alphabet"
            | "deform"
            | "join"
            | "clip"
            | "fill"
            | "attach"
            | "connect"
            | "grid"
            | "role"
    )
}

fn same_unit(a: &Unit, b: &Unit) -> bool {
    let row = |u: &Unit| {
        functor_units::plain(&Row {
            units: vec![u.clone()],
            span: Span::default(),
        })
    };
    row(a) == row(b)
}

fn same_body(a: &Body, b: &Body) -> bool {
    let wrap = |b: &Body| Unit {
        sub: Some(b.clone()),
        ..Unit::new(Base::Nil, Span::default())
    };
    same_unit(&wrap(a), &wrap(b))
}

fn quick_differ(a: &Unit, b: &Unit) -> bool {
    if std::mem::discriminant(&a.base) != std::mem::discriminant(&b.base)
        || a.chain.len() != b.chain.len()
        || a.sub.is_some() != b.sub.is_some()
        || a.sup.is_some() != b.sup.is_some()
    {
        return true;
    }
    match (&a.base, &b.base) {
        (Base::Letter(x), Base::Letter(y)) => x != y,
        (Base::Sign(x), Base::Sign(y)) => x != y,
        (Base::Name(x), Base::Name(y)) => x != y,
        (Base::Number(x), Base::Number(y)) => x != y,
        _ => false,
    }
}

fn anchor_eq(
    pat: &Unit,
    src: &Unit,
    j: usize,
    binds: &mut Vec<(String, Bind)>,
    units: &[Unit],
) -> bool {
    if quick_differ(pat, src) {
        return false;
    }
    let bare = |u: &Unit| Unit {
        sub: None,
        sup: None,
        glued: false,
        ..u.clone()
    };
    if !same_unit(&bare(pat), &bare(src)) {
        return false;
    }
    for (pb, sb, which) in [(&pat.sub, &src.sub, '_'), (&pat.sup, &src.sup, '^')] {
        match (pb, sb) {
            (None, None) => {}
            (Some(p), Some(s)) => {
                let hole = match p {
                    Body::Row(r) => single(r).and_then(hole_name),
                    _ => None,
                };
                match hole {
                    Some(h) => {
                        if let Some((_, old)) = binds.iter().find(|(n, _)| n == h) {
                            let ok = match old {
                                Bind::Slot(k, w) => {
                                    let ob = if *w == '_' {
                                        &units[*k].sub
                                    } else {
                                        &units[*k].sup
                                    };
                                    ob.as_ref().is_some_and(|ob| same_body(ob, s))
                                }
                                _ => false,
                            };
                            if !ok {
                                return false;
                            }
                        } else {
                            binds.push((h.to_string(), Bind::Slot(j, which)));
                        }
                    }
                    None => {
                        if !same_body(p, s) {
                            return false;
                        }
                    }
                }
            }
            _ => return false,
        }
    }
    true
}

fn try_match<'a>(
    p: &'a Pattern,
    units: &[Unit],
    start: usize,
    stops: &[bool],
) -> Option<Match<'a>> {
    let mut j = start;
    let mut binds: Vec<(String, Bind)> = Vec::new();
    for (k, item) in p.items.iter().enumerate() {
        match item {
            PItem::Anchor(a) => {
                let u = units.get(j)?;
                if !anchor_eq(a, u, j, &mut binds, units) {
                    return None;
                }
                j += 1;
            }
            PItem::Hole { name, drop, slots } => {
                let next_anchor = p.items[k + 1..].iter().find_map(|x| match x {
                    PItem::Anchor(a) => Some(a),
                    _ => None,
                });
                let take = match units.get(j) {
                    None => false,
                    Some(u) => {
                        !next_anchor.is_some_and(|a| anchor_eq(a, u, j, &mut binds.clone(), units))
                    }
                };
                let enclosed = slots.is_empty()
                    && k > 0
                    && matches!(p.items[k - 1], PItem::Anchor(_))
                    && matches!(p.items.get(k + 1), Some(PItem::Anchor(_)));
                if enclosed && take {
                    let close = next_anchor?;
                    let e = (j + 1..units.len())
                        .find(|&e| anchor_eq(close, &units[e], e, &mut binds.clone(), units))?;
                    if e - j > 1 {
                        if binds.iter().any(|(n, _)| n == name) {
                            return None;
                        }
                        binds.push((name.clone(), Bind::Run(j, e)));
                        j = e;
                        continue;
                    }
                }
                if !slots.is_empty() {
                    if !take {
                        return None;
                    }
                    let u = &units[j];
                    for (which, sn) in slots {
                        let body = if *which == '_' { &u.sub } else { &u.sup };
                        let body = body.as_ref()?;
                        match binds.iter().find(|(n, _)| n == sn) {
                            Some((_, Bind::Slot(k, w))) => {
                                let ob = if *w == '_' {
                                    &units[*k].sub
                                } else {
                                    &units[*k].sup
                                };
                                if !ob.as_ref().is_some_and(|ob| same_body(ob, body)) {
                                    return None;
                                }
                            }
                            Some(_) => return None,
                            None => binds.push((sn.clone(), Bind::Slot(j, *which))),
                        }
                    }
                }
                let take = take && !(slots.is_empty() && !enclosed && stops[j]);
                let after_name = k > 0
                    && matches!(&p.items[k - 1], PItem::Anchor(a) if matches!(a.base, Base::Name(_)));
                if after_name
                    && slots.is_empty()
                    && !units.get(j).is_some_and(|u| {
                        u.glued && matches!(u.base, Base::Bracket { open: '(', .. })
                    })
                {
                    return None;
                }
                if take && slots.is_empty() && is_call(units, j) {
                    if binds.iter().any(|(n, _)| n == name) {
                        return None;
                    }
                    binds.push((name.clone(), Bind::Run(j, j + 2)));
                    j += 2;
                    continue;
                }
                if !take {
                    return None;
                }
                let bind = Bind::Unit(j, *drop);
                if let Some((_, old)) = binds.iter().find(|(n, _)| n == name) {
                    let same = match (old, &bind) {
                        (Bind::Unit(a, _), Bind::Unit(b, _)) => same_unit(&units[*a], &units[*b]),
                        _ => false,
                    };
                    if !same {
                        return None;
                    }
                } else {
                    binds.push((name.clone(), bind));
                }
                j += 1;
            }
        }
    }
    (j > start).then_some(Match {
        start,
        end: j,
        binds,
        rhs: &p.rhs,
    })
}
