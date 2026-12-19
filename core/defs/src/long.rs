use crate::{Defs, Node, PRIMITIVE_OPS};
use functor_prim::{args, is_value_word, Base, Op, Row, Span, Unit};
use std::collections::HashMap;

const DEPTH: usize = 64;

pub(crate) fn expand(defs: &Defs, row: &[Node]) -> Row {
    let units: Vec<Unit> = row.iter().map(|n| node(defs, n, 0)).collect();
    let span = match (units.first(), units.last()) {
        (Some(a), Some(b)) => Span::new(a.span.start, b.span.end),
        _ => Span::default(),
    };
    Row { units, span }
}

fn node(defs: &Defs, n: &Node, depth: usize) -> Unit {
    match n {
        Node::Atom(b, s) => Unit::new(b.clone(), *s),
        Node::Pair(row, s) => {
            let mut r = expand(defs, row);
            r.span = *s;
            Unit::new(Base::Pair(r), *s)
        }
        Node::Op {
            subject,
            name,
            input,
            span,
        } => {
            let mut u = node(defs, subject, depth);
            u.ops.push(Op {
                name: name.clone(),
                input: input.as_ref().map(|r| expand(defs, r)),
                span: *span,
            });
            u.span = *span;
            u
        }
        Node::App { def, binds, span } => {
            let b: Vec<Unit> = binds.iter().map(|x| node(defs, x, depth)).collect();
            let mut u = apply(defs, *def, b, *span, depth);
            u.span = *span;
            u
        }
    }
}

fn apply(defs: &Defs, d: usize, binds: Vec<Unit>, span: Span, depth: usize) -> Unit {
    let def = &defs.defs[d];
    let env: HashMap<String, Unit> = def.vars.iter().cloned().zip(binds).collect();
    if depth > DEPTH {
        return Unit::new(Base::Nil, span);
    }
    subst(defs, &def.right, &env, span, depth + 1, false)
}

fn subst(
    defs: &Defs,
    u: &Unit,
    env: &HashMap<String, Unit>,
    span: Span,
    depth: usize,
    value: bool,
) -> Unit {
    let bare_var = matches!(u.base, Base::Var { .. }) && u.ops.is_empty();
    let mut cur = match &u.base {
        Base::Var { name, .. } => env
            .get(name)
            .cloned()
            .unwrap_or_else(|| Unit::new(Base::Nil, span)),
        Base::Pair(r) => Unit::new(
            Base::Pair(subst_row(defs, r, env, span, depth, false)),
            span,
        ),
        Base::Name(w) if !(value && is_value_word(w)) => match defs.name_def(w) {
            Some(nd) => {
                let mut x = apply(defs, nd, Vec::new(), span, depth);
                for m in defs.member_defs(w) {
                    x = apply(defs, m, vec![x], span, depth);
                }
                x
            }
            None => Unit::new(u.base.clone(), span),
        },
        b => Unit::new(b.clone(), span),
    };
    for op in &u.ops {
        let prim = PRIMITIVE_OPS.contains(&op.name.as_str());
        let input = op
            .input
            .as_ref()
            .map(|r| subst_row(defs, r, env, span, depth, prim));
        if prim {
            cur.ops.push(Op {
                name: op.name.clone(),
                input,
                span,
            });
        } else if let Some(dd) = defs.dot_def(&op.name) {
            let extra = defs.defs[dd].vars.len() - 1;
            let mut b = vec![cur];
            let given: Vec<Row> = match &input {
                Some(r) if extra > 1 => args(r),
                Some(r) => vec![r.clone()],
                None => Vec::new(),
            };
            for k in 0..extra {
                b.push(match given.get(k) {
                    Some(r) if r.units.len() == 1 => r.units[0].clone(),
                    Some(r) => Unit::new(Base::Pair(r.clone()), span),
                    None => Unit::new(Base::Nil, span),
                });
            }
            cur = apply(defs, dd, b, span, depth);
        } else {
            cur.ops.push(Op {
                name: op.name.clone(),
                input,
                span,
            });
        }
    }
    if !bare_var {
        cur.span = span;
    }
    cur
}

fn subst_row(
    defs: &Defs,
    r: &Row,
    env: &HashMap<String, Unit>,
    span: Span,
    depth: usize,
    value: bool,
) -> Row {
    Row {
        units: r
            .units
            .iter()
            .map(|u| subst(defs, u, env, span, depth, value))
            .collect(),
        span,
    }
}

pub(crate) fn pure(row: &Row) -> Row {
    Row {
        units: row.units.iter().map(pure_unit).collect(),
        span: row.span,
    }
}

fn pure_unit(u: &Unit) -> Unit {
    let ops: Vec<Op> = u
        .ops
        .iter()
        .map(|o| Op {
            name: o.name.clone(),
            input: o.input.as_ref().map(pure),
            span: o.span,
        })
        .collect();
    if let Base::Pair(r) = &u.base {
        let inner = pure(r);
        if inner.units.len() == 1 {
            let mut one = inner.units.into_iter().next().unwrap();
            one.ops.extend(ops);
            one.span = u.span;
            return one;
        }
        return Unit {
            base: Base::Pair(inner),
            ops,
            span: u.span,
            glued: u.glued,
            base_span: u.base_span,
        };
    }
    Unit {
        base: u.base.clone(),
        ops,
        span: u.span,
        glued: u.glued,
        base_span: u.base_span,
    }
}

pub(crate) fn loops(defs: &Defs, k: usize) -> bool {
    let mut stack = vec![(k, 0usize)];
    let mut seen = std::collections::HashSet::new();
    while let Some((d, depth)) = stack.pop() {
        for r in refs(defs, &defs.defs[d].right) {
            if r == k {
                return true;
            }
            if depth < DEPTH && seen.insert(r) {
                stack.push((r, depth + 1));
            }
        }
    }
    false
}

fn refs(defs: &Defs, u: &Unit) -> Vec<usize> {
    let mut out = Vec::new();
    fn walk(defs: &Defs, u: &Unit, out: &mut Vec<usize>, value: bool) {
        match &u.base {
            Base::Name(w) if !(value && is_value_word(w)) => {
                out.extend(defs.name_def(w));
                out.extend(defs.member_defs(w));
            }
            Base::Pair(r) => r.units.iter().for_each(|x| walk(defs, x, out, false)),
            _ => {}
        }
        for o in &u.ops {
            let prim = PRIMITIVE_OPS.contains(&o.name.as_str());
            if !prim {
                out.extend(defs.dot_def(&o.name));
            }
            if let Some(r) = &o.input {
                r.units.iter().for_each(|x| walk(defs, x, out, prim));
            }
        }
    }
    walk(defs, u, &mut out, false);
    out
}
