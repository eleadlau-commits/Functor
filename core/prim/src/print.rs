use crate::tree::{Base, Row, Unit};

pub fn print(row: &Row) -> String {
    let mut s = String::new();
    row_into(&mut s, row, false);
    s
}

pub fn print_unit(u: &Unit) -> String {
    let mut s = String::new();
    unit_into(&mut s, u);
    s
}

fn row_into(s: &mut String, row: &Row, input: bool) {
    for (i, u) in row.units.iter().enumerate() {
        if i > 0 {
            let tight = u.is_sign(',') || u.is_sign(';');
            let after_sep = row.units[i - 1].is_sign(',') || row.units[i - 1].is_sign(';');
            if !(tight || (input && after_sep)) {
                s.push(' ');
            }
        }
        unit_into(s, u);
    }
}

fn unit_into(s: &mut String, u: &Unit) {
    match &u.base {
        Base::Nil => s.push_str("()"),
        Base::Letter(c) | Base::Sign(c) => s.push(*c),
        Base::Number(n) | Base::Name(n) => s.push_str(n),
        Base::Text(t) => {
            s.push('"');
            s.push_str(t);
            s.push('"');
        }
        Base::Pair(r) => {
            s.push('(');
            row_into(s, r, false);
            s.push(')');
        }
        Base::Var { name, ty } => {
            s.push('?');
            s.push_str(name);
            if let Some(t) = ty {
                s.push(':');
                s.push_str(t);
            }
        }
    }
    for o in &u.ops {
        s.push('.');
        s.push_str(&o.name);
        if let Some(r) = &o.input {
            s.push('(');
            row_into(s, r, true);
            s.push(')');
        }
    }
}
