use crate::tree::{Base, Body, Op, Row, Unit};

pub fn print(row: &Row) -> String {
    print_row(row)
}

fn print_row(row: &Row) -> String {
    let mut out = String::new();
    let mut prev: Option<(&Unit, String)> = None;
    for u in &row.units {
        let s = print_unit(u);
        if let Some((p, ps)) = &prev {
            if !u.glued || needs_space(p, ps, &s) {
                out.push(' ');
            }
        }
        out.push_str(&s);
        prev = Some((u, s));
    }
    out
}

#[derive(PartialEq)]
enum Tail {
    Op,
    Hole,
    Other,
}

fn tail(u: &Unit) -> Tail {
    let slot = u.sup.as_ref().or(u.sub.as_ref());
    if let Some(b) = slot {
        return match b {
            Body::Row(r) if r.units.len() == 1 && bare(&r.units[0]) => tail(&r.units[0]),
            _ => Tail::Other,
        };
    }
    match u.chain.last() {
        Some(Op { args: None, .. }) => Tail::Op,
        Some(_) => Tail::Other,
        None if matches!(u.base, Base::Hole(_)) => Tail::Hole,
        None => Tail::Other,
    }
}

fn needs_space(p: &Unit, ps: &str, cur: &str) -> bool {
    let a = match ps.chars().last() {
        Some(a) => a,
        None => return true,
    };
    let b = match cur.chars().next() {
        Some(b) => b,
        None => return true,
    };
    if b == '.' || b == '_' || b == '^' {
        return true;
    }
    if a == '_' || a == '^' {
        return true;
    }
    let t = tail(p);
    if t == Tail::Op && (b.is_ascii_alphanumeric() || b == '(') {
        return true;
    }
    if t == Tail::Hole && b.is_ascii_alphanumeric() {
        return true;
    }
    if a.is_ascii_alphabetic() && b.is_ascii_alphabetic() {
        return true;
    }
    if a.is_ascii_digit() && b.is_ascii_digit() {
        return true;
    }
    if a == '?' && b.is_ascii_alphanumeric() {
        return true;
    }
    if a == '.' && b.is_ascii_alphanumeric() {
        return true;
    }
    false
}

fn print_unit(u: &Unit) -> String {
    let mut s = match &u.base {
        Base::Nil => {
            if u.chain.is_empty() && !u.has_slots() {
                "nil".to_string()
            } else {
                String::new()
            }
        }
        Base::Name(n) | Base::Word(n) | Base::Number(n) => n.clone(),
        Base::Letter(c) | Base::Sign(c) => c.to_string(),
        Base::Text(t) => format!("\"{t}\""),
        Base::Hole(h) => format!("?{h}"),
        Base::Bracket { open, close, body } => format!("{open}{}{close}", print_body(body)),
    };
    for op in &u.chain {
        s.push('.');
        s.push_str(&op.name);
        if let Some(args) = &op.args {
            s.push('(');
            s.push_str(&args.iter().map(print_row).collect::<Vec<_>>().join(", "));
            s.push(')');
        }
    }
    if let Some(b) = &u.sub {
        s.push('_');
        s.push_str(&print_slot(b));
    }
    if let Some(b) = &u.sup {
        s.push('^');
        s.push_str(&print_slot(b));
    }
    s
}

fn print_body(b: &Body) -> String {
    match b {
        Body::Row(r) => print_row(r),
        Body::Grid(rows) => rows
            .iter()
            .map(|cells| cells.iter().map(print_row).collect::<Vec<_>>().join(", "))
            .collect::<Vec<_>>()
            .join("; "),
    }
}

fn bare(u: &Unit) -> bool {
    !u.has_slots()
        && matches!(
            u.base,
            Base::Letter(_)
                | Base::Name(_)
                | Base::Number(_)
                | Base::Text(_)
                | Base::Hole(_)
                | Base::Nil
                | Base::Word(_)
                | Base::Sign(_)
        )
        && !(matches!(u.base, Base::Nil) && u.chain.is_empty())
        && !matches!(u.base, Base::Word(_))
        && !matches!(u.base, Base::Sign(',' | ';' | ')' | ']' | '}'))
}

fn print_slot(b: &Body) -> String {
    match b {
        Body::Row(r) if r.units.is_empty() => String::new(),
        Body::Row(r) if r.units.len() == 1 && bare(&r.units[0]) => print_unit(&r.units[0]),
        _ => format!("({})", print_body(b)),
    }
}

pub fn outline(row: &Row) -> String {
    let mut out = String::new();
    outline_row(row, 0, &mut out);
    out
}

fn pad(depth: usize) -> String {
    "  ".repeat(depth)
}

fn outline_row(row: &Row, depth: usize, out: &mut String) {
    if row.units.is_empty() {
        out.push_str(&format!("{}nil (empty row)\n", pad(depth)));
    }
    for u in &row.units {
        outline_unit(u, depth, out);
    }
}

fn outline_unit(u: &Unit, depth: usize, out: &mut String) {
    let base = match &u.base {
        Base::Nil => "nil".to_string(),
        Base::Name(n) => format!("name {n}"),
        Base::Word(w) => format!("word {w}"),
        Base::Letter(c) => format!("letter {c}"),
        Base::Number(n) => format!("number {n}"),
        Base::Sign(c) => format!("sign {c}"),
        Base::Text(t) => format!("text \"{t}\""),
        Base::Hole(h) => format!("hole ?{h}"),
        Base::Bracket { open, close, .. } => format!("bracket {open}{close}"),
    };
    let chain: String = u.chain.iter().map(|o| format!(".{}", o.name)).collect();
    let glue = if u.glued { "  (glued)" } else { "" };
    out.push_str(&format!(
        "{}unit: {base}{chain}  [{}..{}]{glue}\n",
        pad(depth),
        u.span.start,
        u.span.end
    ));
    if let Base::Bracket { body, .. } = &u.base {
        outline_body(body, "inside", depth + 1, out);
    }
    for op in &u.chain {
        if let Some(args) = &op.args {
            for (i, a) in args.iter().enumerate() {
                out.push_str(&format!(
                    "{}.{} input {}:\n",
                    pad(depth + 1),
                    op.name,
                    i + 1
                ));
                outline_row(a, depth + 2, out);
            }
        }
    }
    if let Some(b) = &u.sub {
        outline_body(b, "slot sub", depth + 1, out);
    }
    if let Some(b) = &u.sup {
        outline_body(b, "slot sup", depth + 1, out);
    }
}

fn outline_body(b: &Body, label: &str, depth: usize, out: &mut String) {
    match b {
        Body::Row(r) => {
            out.push_str(&format!("{}{label}:\n", pad(depth)));
            outline_row(r, depth + 1, out);
        }
        Body::Grid(rows) => {
            out.push_str(&format!(
                "{}{label}: grid {} rows\n",
                pad(depth),
                rows.len()
            ));
            for (i, cells) in rows.iter().enumerate() {
                for (j, c) in cells.iter().enumerate() {
                    out.push_str(&format!("{}cell {}.{}:\n", pad(depth + 1), i + 1, j + 1));
                    outline_row(c, depth + 2, out);
                }
            }
        }
    }
}
