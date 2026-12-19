use crate::{Class, Defs, Node};
use functor_prim::{Base, Level};

pub(crate) fn canonical(defs: &Defs, row: &[Node]) -> String {
    let mut s = String::new();
    row_into(defs, &mut s, row, false);
    s
}

fn is_sep(n: &Node) -> bool {
    matches!(n, Node::Atom(Base::Sign(',' | ';'), _))
}

fn row_into(defs: &Defs, s: &mut String, row: &[Node], input: bool) {
    row_in(defs, s, row, input, false)
}

fn row_in(defs: &Defs, s: &mut String, row: &[Node], input: bool, pair: bool) {
    let alone = pair && row.len() == 1;
    for (i, n) in row.iter().enumerate() {
        if i > 0 && !(is_sep(n) || (input && is_sep(&row[i - 1]))) {
            s.push(' ');
        }
        node_into(defs, s, n, alone);
    }
}

fn base_text(b: &Base) -> String {
    let mut u = functor_prim::Unit::new(b.clone(), Default::default());
    u.ops.clear();
    functor_prim::print_unit(&u)
}

pub(crate) fn is_object(defs: &Defs, n: &Node) -> bool {
    match n {
        Node::Pair(..) => true,
        Node::App { def, binds, .. } => match defs.defs[*def].class {
            Class::Member => is_object(defs, &binds[0]),
            _ => true,
        },
        Node::Atom(Base::Name(_), _) => true,
        Node::Op { subject, .. } => is_object(defs, subject),
        _ => false,
    }
}

fn ends_in_dot(defs: &Defs, n: &Node) -> bool {
    match n {
        Node::Op { input: None, .. } => true,
        Node::App { def, binds, .. } => {
            let d = &defs.defs[*def];
            match d.class {
                Class::Dot => d.vars.len() == 1,
                Class::Member => ends_in_dot(defs, &binds[0]),
                _ => false,
            }
        }
        _ => false,
    }
}

fn wrapped(defs: &Defs, n: &Node) -> String {
    let mut s = String::new();
    if matches!(n, Node::Pair(..)) {
        node_into(defs, &mut s, n, false);
    } else {
        s.push('(');
        node_into(defs, &mut s, n, true);
        s.push(')');
    }
    s
}

fn plain(defs: &Defs, n: &Node, in_pair: bool) -> String {
    let mut s = String::new();
    node_into(defs, &mut s, n, in_pair);
    s
}

fn node_into(defs: &Defs, s: &mut String, n: &Node, in_pair: bool) {
    match n {
        Node::Atom(b, _) => s.push_str(&base_text(b)),
        Node::Pair(row, _) => {
            s.push('(');
            row_in(defs, s, row, false, true);
            s.push(')');
        }
        Node::Op {
            subject,
            name,
            input,
            ..
        } => {
            s.push_str(&plain(defs, subject, false));
            s.push('.');
            s.push_str(name);
            if let Some(r) = input {
                s.push('(');
                row_into(defs, s, r, true);
                s.push(')');
            }
        }
        Node::App { def, binds, .. } => {
            let d = &defs.defs[*def];
            match d.class {
                Class::Name => s.push_str(d.word.as_deref().unwrap_or("")),
                Class::Member => node_into(defs, s, &binds[0], in_pair),
                Class::Dot => {
                    let sub = &binds[0];
                    if is_object(defs, sub) {
                        s.push_str(&plain(defs, sub, false));
                    } else {
                        s.push_str(&wrapped(defs, sub));
                    }
                    s.push('.');
                    s.push_str(dot_name(d));
                    for b in &binds[1..] {
                        s.push_str(&wrapped(defs, b));
                    }
                }
                Class::Chain | Class::Unit => {
                    let mut body = String::new();
                    let first_ext = match (&d.left.first(), &d.extends) {
                        (Some(Node::Atom(Base::Var { name, .. }, _)), Some(e)) => name == e,
                        _ => false,
                    };
                    let mut pieces: Vec<String> = Vec::new();
                    for (k, p) in d.left.iter().enumerate() {
                        let piece = match p {
                            Node::Atom(Base::Var { name, .. }, _) => {
                                let idx = d.vars.iter().position(|v| v == name).unwrap_or(0);
                                let b = &binds[idx];
                                if k == 0 && first_ext && is_object(defs, b) {
                                    plain(defs, b, false)
                                } else {
                                    wrapped(defs, b)
                                }
                            }
                            other => plain(defs, other, false),
                        };
                        pieces.push(piece);
                    }
                    if first_ext && pieces.len() > 1 {
                        let b0 = {
                            let Node::Atom(Base::Var { name, .. }, _) = &d.left[0] else {
                                unreachable!()
                            };
                            &binds[d.vars.iter().position(|v| v == name).unwrap_or(0)]
                        };
                        if pieces[1].starts_with('(')
                            && !pieces[0].starts_with('(')
                            && ends_in_dot(defs, b0)
                        {
                            pieces[0] = format!("({})", pieces[0]);
                        }
                    }
                    for p in pieces {
                        body.push_str(&p);
                    }
                    if d.class == Class::Unit && !in_pair {
                        s.push('(');
                        s.push_str(&body);
                        s.push(')');
                    } else {
                        s.push_str(&body);
                    }
                }
            }
        }
    }
}

fn dot_name(d: &crate::Def) -> &str {
    let t = &d.left_text;
    let start = t.find('.').map(|k| k + 1).unwrap_or(0);
    let rest = &t[start..];
    let end = rest
        .find(|c: char| !c.is_alphabetic())
        .unwrap_or(rest.len());
    &rest[..end]
}

pub(crate) fn pure(defs: &Defs, src: &str) -> String {
    let mut text = defs.canonical(src);
    let target = functor_prim::plain(&defs.pure_long(&text));
    let base_warn = warn_count(defs, &text);
    loop {
        let short = defs.read(&text);
        let mut spans = Vec::new();
        collect_pairs(&short.row, &mut spans);
        let mut changed = false;
        for sp in spans {
            let cand = format!(
                "{}{}{}",
                &text[..sp.start],
                &text[sp.start + 1..sp.end - 1],
                &text[sp.end..]
            );
            let r = defs.read(&cand);
            if r.diags.iter().any(|d| d.level == Level::Error) {
                continue;
            }
            if warn_count(defs, &cand) > base_warn {
                continue;
            }
            if functor_prim::plain(&defs.pure_long(&cand)) == target {
                text = cand;
                changed = true;
                break;
            }
        }
        if !changed {
            return text;
        }
    }
}

fn warn_count(defs: &Defs, src: &str) -> usize {
    defs.read(src)
        .diags
        .iter()
        .filter(|d| d.level == Level::Warning)
        .count()
}

fn collect_pairs(row: &[Node], out: &mut Vec<functor_prim::Span>) {
    for n in row {
        collect(n, out);
    }
}

fn collect(n: &Node, out: &mut Vec<functor_prim::Span>) {
    match n {
        Node::Atom(..) => {}
        Node::Pair(r, s) => {
            out.push(*s);
            collect_pairs(r, out);
        }
        Node::Op { subject, input, .. } => {
            collect(subject, out);
            if let Some(r) = input {
                collect_pairs(r, out);
            }
        }
        Node::App { binds, .. } => {
            for b in binds {
                collect(b, out);
            }
        }
    }
}
