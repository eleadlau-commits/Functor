use std::collections::HashMap;

use functor_units::{parse, Base, Body, Level, Names, Op, Row, Span, Unit};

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
    raw: Vec<Op>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DefDiag {
    pub line: usize,
    pub message: String,
}

#[derive(Default)]
pub struct Defs {
    templates: HashMap<String, Template>,
    members: HashMap<String, String>,
    pub diags: Vec<DefDiag>,
}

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
        } else {
            units.push(subst_unit(u, map));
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

fn respan_row(r: &Row, s: Span) -> Row {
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
            '=' if !quote && depth == 0 => return Some((&line[..i], &line[i + 1..])),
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
        let mut d = Defs::empty();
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
                        } else if let Some(old) = d.members.get(m) {
                            d.diags.push(DefDiag {
                                line: n,
                                message: format!("`{m}` is already a member of `{old}`."),
                            });
                        } else {
                            d.members.insert(m.to_string(), ty.clone());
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

    fn body(&self, rhs: &str, me: &str, names: &Names) -> Result<Vec<Op>, String> {
        let p = parse(rhs.trim(), names);
        if let Some(e) = p.diags.iter().find(|d| d.level == Level::Error) {
            return Err(format!("Right side: {}", e.text));
        }
        let [u] = p.row.units.as_slice() else {
            return Err(format!(
                "The right side must be one unit that starts with `?{me}`."
            ));
        };
        if !matches!(&u.base, Base::Hole(h) if h == me) || u.has_slots() {
            return Err(format!(
                "The right side must start with `?{me}` and add operations to it. Patterns such as `?(a)/?(b)` come in the next step."
            ));
        }
        Ok(u.chain.clone())
    }

    fn sym_line(&mut self, rest: &str, n: usize, names: &Names) -> Result<(), String> {
        let (lhs, rhs) = split_eq(rest).ok_or("A sym line needs `=`.")?;
        let p = parse(lhs.trim(), names);
        let pattern_help = "This step supports `?a.name` and `?a.name(?b, …)`. Patterns such as `d?f/d?x` come in the next step.";
        let [u] = p.row.units.as_slice() else {
            return Err(pattern_help.into());
        };
        let (Base::Hole(me), [op], false) = (&u.base, u.chain.as_slice(), u.has_slots()) else {
            return Err(pattern_help.into());
        };
        let mut params = Vec::new();
        for r in op.args.iter().flatten() {
            let h = single(r).and_then(hole_name).ok_or(pattern_help)?;
            if h == me || params.iter().any(|p| p == h) {
                return Err(format!("The hole `?{h}` is used twice on the left."));
            }
            params.push(h.to_string());
        }
        let raw = self.body(rhs, me, names)?;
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
            raw,
        })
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
        let raw = self.body(rhs, "", names)?;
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
            raw,
        })
    }

    fn add(&mut self, t: Template) -> Result<(), String> {
        if let Some(old) = self.templates.get(&t.name) {
            return Err(format!(
                "`{}` is already defined on line {}.",
                t.name,
                old.line + 1
            ));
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
        let mut map: HashMap<String, Row> = HashMap::new();
        for (k, p) in t.params.iter().enumerate() {
            let row = match args.and_then(|a| a.get(k)) {
                Some(r) => r.clone(),
                None => respan_row(&hole_row(p), span),
            };
            map.insert(p.clone(), row);
        }
        t.steps
            .iter()
            .map(|st| {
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
        let mut out = Vec::new();
        let member = self.type_of(&u.base);
        let fill = member.and_then(|t| u.chain.iter().position(|o| o.name == t.name));
        if let Some(t) = member {
            let (args, span) = match fill {
                Some(k) => (u.chain[k].args.as_ref(), u.chain[k].span),
                None => (None, u.span),
            };
            out.extend(self.apply(t, args, span, fill));
        }
        for (k, op) in u.chain.iter().enumerate() {
            if Some(k) == fill {
                continue;
            }
            match self.templates.get(&op.name) {
                Some(t) => out.extend(self.apply(t, op.args.as_ref(), op.span, Some(k))),
                None => out.push(Eff {
                    op: op.clone(),
                    source: Some(k),
                    from_source: vec![true; op.args.as_ref().map_or(0, |a| a.len())],
                }),
            }
        }
        out
    }

    pub fn expand_unit(&self, u: &Unit) -> Unit {
        Unit {
            chain: self.effective(u).into_iter().map(|e| e.op).collect(),
            ..u.clone()
        }
    }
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
            | "group"
            | "grid"
            | "role"
    )
}
