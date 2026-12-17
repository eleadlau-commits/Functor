use crate::parse::{Diag, Level};
use crate::tree::{Base, Body, Row, Unit};

pub fn to_json(row: &Row, diags: &[Diag]) -> String {
    let mut out = String::from("{\"row\":");
    row_json(row, &mut out);
    out.push_str(",\"diags\":[");
    for (i, d) in diags.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"span\":[{},{}],\"level\":\"{}\",\"text\":{},\"hint\":{}}}",
            d.span.start,
            d.span.end,
            if d.level == Level::Error {
                "error"
            } else {
                "warning"
            },
            esc(&d.text),
            d.hint.as_deref().map(esc).unwrap_or_else(|| "null".into())
        ));
    }
    out.push_str("]}");
    out
}

fn esc(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn row_json(row: &Row, out: &mut String) {
    out.push('[');
    for (i, u) in row.units.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        unit_json(u, out);
    }
    out.push(']');
}

fn body_json(b: &Body, out: &mut String) {
    match b {
        Body::Row(r) => {
            out.push_str("{\"row\":");
            row_json(r, out);
            out.push('}');
        }
        Body::Grid(rows) => {
            out.push_str("{\"grid\":[");
            for (i, cells) in rows.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push('[');
                for (j, c) in cells.iter().enumerate() {
                    if j > 0 {
                        out.push(',');
                    }
                    row_json(c, out);
                }
                out.push(']');
            }
            out.push_str("]}");
        }
    }
}

fn unit_json(u: &Unit, out: &mut String) {
    out.push_str(&format!(
        "{{\"span\":[{},{}],\"glued\":{},\"base\":",
        u.span.start, u.span.end, u.glued
    ));
    match &u.base {
        Base::Nil => out.push_str("{\"kind\":\"nil\"}"),
        Base::Name(s) => out.push_str(&format!("{{\"kind\":\"name\",\"text\":{}}}", esc(s))),
        Base::Word(s) => out.push_str(&format!("{{\"kind\":\"word\",\"text\":{}}}", esc(s))),
        Base::Letter(c) => out.push_str(&format!(
            "{{\"kind\":\"letter\",\"text\":{}}}",
            esc(&c.to_string())
        )),
        Base::Number(s) => out.push_str(&format!("{{\"kind\":\"number\",\"text\":{}}}", esc(s))),
        Base::Sign(c) => out.push_str(&format!(
            "{{\"kind\":\"sign\",\"text\":{}}}",
            esc(&c.to_string())
        )),
        Base::Text(s) => out.push_str(&format!("{{\"kind\":\"text\",\"text\":{}}}", esc(s))),
        Base::Hole(s) => out.push_str(&format!("{{\"kind\":\"hole\",\"text\":{}}}", esc(s))),
        Base::Bracket { open, close, body } => {
            out.push_str(&format!(
                "{{\"kind\":\"bracket\",\"open\":{},\"close\":{},\"body\":",
                esc(&open.to_string()),
                esc(&close.to_string())
            ));
            body_json(body, out);
            out.push('}');
        }
    }
    out.push_str(",\"chain\":[");
    for (i, op) in u.chain.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            "{{\"name\":{},\"span\":[{},{}],\"args\":",
            esc(&op.name),
            op.span.start,
            op.span.end
        ));
        match &op.args {
            None => out.push_str("null"),
            Some(args) => {
                out.push('[');
                for (j, a) in args.iter().enumerate() {
                    if j > 0 {
                        out.push(',');
                    }
                    row_json(a, out);
                }
                out.push(']');
            }
        }
        out.push('}');
    }
    out.push(']');
    for (key, slot) in [("sub", &u.sub), ("sup", &u.sup)] {
        out.push_str(&format!(",\"{key}\":"));
        match slot {
            None => out.push_str("null"),
            Some(b) => body_json(b, out),
        }
    }
    out.push('}');
}
