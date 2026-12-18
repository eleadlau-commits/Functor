use crate::reader::read_pattern;
use crate::{Class, Def, Defs, Type, TypeBody};
use functor_prim::{Base, Options, Unit};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq)]
pub struct LineDiag {
    pub line: usize,
    pub text: String,
}

struct Raw {
    line: usize,
    left: String,
    right: String,
    meaning: Option<String>,
}

fn split_meaning(left: &str) -> (String, Option<String>) {
    let l = left.trim_end();
    if l.ends_with('"') {
        if let Some(open) = l[..l.len() - 1].rfind('"') {
            let m = l[open + 1..l.len() - 1].to_string();
            return (l[..open].trim().to_string(), Some(m));
        }
    }
    (l.trim().to_string(), None)
}

fn split_eq(rest: &str) -> Option<(String, String)> {
    let mut quote = false;
    let b = rest.as_bytes();
    for k in 0..b.len() {
        if b[k] == b'"' {
            quote = !quote;
        }
        if !quote && k + 2 < b.len() && &rest[k..k + 3] == " = " {
            return Some((rest[..k].to_string(), rest[k + 3..].to_string()));
        }
    }
    None
}

struct Pieces {
    words: Vec<String>,
    dots: Vec<String>,
    signs: Vec<char>,
    vars: Vec<String>,
    first_is_var: bool,
    dot_after_first_var: bool,
}

fn pieces(left: &str) -> Pieces {
    let c: Vec<char> = left.chars().collect();
    let mut p = Pieces {
        words: Vec::new(),
        dots: Vec::new(),
        signs: Vec::new(),
        vars: Vec::new(),
        first_is_var: c.first() == Some(&'?'),
        dot_after_first_var: false,
    };
    let mut k = 0;
    let mut var_count = 0;
    while k < c.len() {
        let ch = c[k];
        if ch == '?' {
            k += 1;
            let mut name = String::new();
            while k < c.len() && c[k].is_alphabetic() {
                name.push(c[k]);
                k += 1;
            }
            if k < c.len() && c[k] == ':' {
                k += 1;
                while k < c.len() && c[k].is_alphabetic() {
                    k += 1;
                }
            }
            if !p.vars.contains(&name) {
                p.vars.push(name);
            }
            var_count += 1;
            if var_count == 1 && k < c.len() && c[k] == '.' {
                p.dot_after_first_var = true;
            }
        } else if ch == '.' {
            k += 1;
            let mut w = String::new();
            while k < c.len() && c[k].is_alphabetic() {
                w.push(c[k]);
                k += 1;
            }
            p.dots.push(w);
        } else if ch.is_alphanumeric() {
            let mut w = String::new();
            while k < c.len() && c[k].is_alphanumeric() {
                w.push(c[k]);
                k += 1;
            }
            p.words.push(w);
        } else if ch.is_whitespace() {
            k += 1;
        } else {
            p.signs.push(ch);
            k += 1;
        }
    }
    p
}

fn right_vars(u: &Unit, out: &mut Vec<String>) {
    fn row(r: &functor_prim::Row, out: &mut Vec<String>) {
        for u in &r.units {
            right_vars(u, out);
        }
    }
    match &u.base {
        Base::Var { name, .. } => {
            if !out.contains(name) {
                out.push(name.clone())
            }
        }
        Base::Pair(r) => row(r, out),
        _ => {}
    }
    for o in &u.ops {
        if let Some(r) = &o.input {
            row(r, out);
        }
    }
}

impl Defs {
    pub fn load(text: &str, glyph_name: Box<dyn Fn(&str) -> bool + Send + Sync>) -> Defs {
        let mut d = Defs {
            defs: Vec::new(),
            types: HashMap::new(),
            diags: Vec::new(),
            words: HashSet::new(),
            dots: HashSet::new(),
            anchor_signs: HashSet::new(),
            glyph_name,
            chain_order: Vec::new(),
            unit_order: Vec::new(),
        };
        let mut syms = Vec::new();
        let mut shapes: Vec<(String, usize, Vec<String>)> = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line_no = n + 1;
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            let (kw, rest) = match t.split_once(' ') {
                Some(x) => x,
                None => {
                    d.line_err(line_no, "A line must start with sym or type.");
                    continue;
                }
            };
            let Some((left, right)) = split_eq(rest) else {
                d.line_err(
                    line_no,
                    "A definition needs \" = \" with a space on each side.",
                );
                continue;
            };
            let (left, meaning) = split_meaning(&left);
            match kw {
                "sym" => syms.push(Raw {
                    line: line_no,
                    left,
                    right: right.trim().to_string(),
                    meaning,
                }),
                "type" => {
                    let items: Vec<String> = right
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    if items.iter().any(|s| s.contains('?')) {
                        shapes.push((left.clone(), line_no, items));
                        d.types.insert(
                            left.clone(),
                            Type {
                                name: left,
                                meaning,
                                body: TypeBody::Shapes(Vec::new()),
                            },
                        );
                    } else {
                        for m in &items {
                            d.words.insert(m.clone());
                        }
                        d.types.insert(
                            left.clone(),
                            Type {
                                name: left,
                                meaning,
                                body: TypeBody::Members(items),
                            },
                        );
                    }
                }
                _ => d.line_err(line_no, "A line must start with sym or type."),
            }
        }
        let mut seen: HashMap<String, usize> = HashMap::new();
        for raw in &syms {
            let left_compact: String = raw.left.split_whitespace().collect();
            if let Some(first) = seen.get(&left_compact) {
                let f = *first;
                d.line_err(
                    raw.line,
                    &format!(
                        "This left side is already defined on line {f}. Edit that line instead."
                    ),
                );
                continue;
            }
            seen.insert(left_compact, raw.line);
            if raw.left.contains(['(', ')', ',', ';', '"']) {
                d.line_err(
                    raw.line,
                    "The left side has no brackets, commas or quotes: they belong to the original syntax.",
                );
                continue;
            }
            let p = pieces(&raw.left);
            if p.words
                .iter()
                .any(|w| w.starts_with(|c: char| c.is_ascii_digit()))
            {
                d.line_err(raw.line, "An anchor never starts with a digit.");
                continue;
            }
            let opts = Options {
                vars: true,
                is_name: &|_| true,
            };
            let rr = functor_prim::read(&raw.right, &opts);
            if let Some(e) = rr.diags.first() {
                d.line_err(raw.line, &format!("Right side: {}", e.text));
                continue;
            }
            if rr.row.units.len() != 1 {
                d.line_err(
                    raw.line,
                    "The right side must be one unit. Put a row in brackets.",
                );
                continue;
            }
            let right = rr.row.units[0].clone();
            let mut rv = Vec::new();
            right_vars(&right, &mut rv);
            let mut lv = p.vars.clone();
            lv.sort();
            rv.sort();
            if lv != rv {
                d.line_err(
                    raw.line,
                    "The variables on the left and on the right must be the same.",
                );
                continue;
            }
            let only_var = p.words.is_empty() && p.dots.is_empty() && p.signs.is_empty();
            let class = if p.vars.is_empty()
                && p.words.len() == 1
                && p.signs.is_empty()
                && p.dots.is_empty()
            {
                Class::Name
            } else if only_var && p.vars.len() == 1 && raw.left.contains(':') {
                Class::Member
            } else if p.first_is_var
                && p.dot_after_first_var
                && p.signs.is_empty()
                && p.words.is_empty()
            {
                Class::Dot
            } else if matches!(right.base, Base::Var { .. }) {
                Class::Chain
            } else {
                Class::Unit
            };
            if only_var && class != Class::Member {
                let typed = raw.left.contains(':');
                if !typed {
                    d.line_err(raw.line, "A definition needs exactly one anchor.");
                    continue;
                }
            }
            let extends = match &right.base {
                Base::Var { name, .. } => Some(name.clone()),
                _ => None,
            };
            if class == Class::Name {
                d.words.insert(p.words[0].clone());
            }
            if class == Class::Dot {
                d.dots.insert(p.dots[0].clone());
            } else {
                for w in &p.words {
                    d.words.insert(w.clone());
                }
                for s in &p.signs {
                    if *s != ':' {
                        d.anchor_signs.insert(*s);
                    }
                }
            }
            let member_type = if class == Class::Member {
                raw.left.split(':').nth(1).map(|s| s.trim().to_string())
            } else {
                None
            };
            d.defs.push(Def {
                left: Vec::new(),
                left_text: raw.left.clone(),
                right,
                meaning: raw.meaning.clone(),
                vars: p.vars.clone(),
                class,
                word: if class == Class::Name {
                    Some(p.words[0].clone())
                } else {
                    member_type
                },
                extends,
                line: raw.line,
            });
        }
        for k in 0..d.defs.len() {
            if matches!(d.defs[k].class, Class::Chain | Class::Unit) {
                let (pat, diags) = read_pattern(&d, &d.defs[k].left_text.clone(), false);
                if let Some(e) = diags.first() {
                    let line = d.defs[k].line;
                    d.line_err(line, &format!("Left side: {}", e.text));
                }
                d.defs[k].left = pat;
            }
        }
        let mut chain: Vec<usize> = Vec::new();
        let mut unit: Vec<usize> = Vec::new();
        for (k, def) in d.defs.iter().enumerate() {
            if def.left.is_empty() {
                continue;
            }
            match def.class {
                Class::Chain => chain.push(k),
                Class::Unit => unit.push(k),
                _ => {}
            }
        }
        let key = |d: &Defs, k: &usize| {
            let def = &d.defs[*k];
            (std::cmp::Reverse(def.left.len()), def.vars.len())
        };
        chain.sort_by_key(|k| key(&d, k));
        unit.sort_by_key(|k| key(&d, k));
        d.chain_order = chain;
        d.unit_order = unit;
        for (name, line, items) in shapes {
            let mut nodes = Vec::new();
            for it in items {
                let (pat, diags) = read_pattern(&d, &it, true);
                if let Some(e) = diags.first() {
                    d.line_err(line, &format!("Shape {it}: {}", e.text));
                } else if pat.len() != 1 {
                    d.line_err(line, &format!("The shape {it} must read as one unit."));
                } else {
                    nodes.push(pat.into_iter().next().unwrap());
                }
            }
            if let Some(t) = d.types.get_mut(&name) {
                t.body = TypeBody::Shapes(nodes);
            }
        }
        for k in 0..d.defs.len() {
            if crate::long::loops(&d, k) {
                let line = d.defs[k].line;
                d.line_err(line, "This definition leads back to itself.");
            }
        }
        d
    }

    fn line_err(&mut self, line: usize, text: &str) {
        self.diags.push(LineDiag {
            line,
            text: text.to_string(),
        });
    }

    pub(crate) fn name_def(&self, w: &str) -> Option<usize> {
        self.defs
            .iter()
            .position(|d| d.class == Class::Name && d.word.as_deref() == Some(w))
    }

    pub(crate) fn dot_def(&self, name: &str) -> Option<usize> {
        self.defs.iter().position(|d| {
            d.class == Class::Dot
                && pieces(&d.left_text).dots.first().map(|s| s.as_str()) == Some(name)
        })
    }

    pub(crate) fn member_defs(&self, w: &str) -> Vec<usize> {
        let mut out = Vec::new();
        for (k, d) in self.defs.iter().enumerate() {
            if d.class != Class::Member {
                continue;
            }
            let Some(t) = d.word.as_deref() else { continue };
            if let Some(Type {
                body: TypeBody::Members(m),
                ..
            }) = self.types.get(t)
            {
                if m.iter().any(|x| x == w) {
                    out.push(k);
                }
            }
        }
        out
    }
}
