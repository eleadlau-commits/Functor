use functor_defs::{Defs, TypeBody, STD};

fn first_member(defs: &Defs, ty: &str) -> Option<String> {
    match &defs.types.get(ty)?.body {
        TypeBody::Members(m) => m.first().cloned(),
        TypeBody::Shapes(_) => {
            let line = STD.lines().find(|l| l.starts_with(&format!("type {ty} ")))?;
            let first = line.split_once(" = ")?.1.split(", ").next()?;
            Some(example(defs, first, false))
        }
    }
}

fn example(defs: &Defs, left: &str, grid: bool) -> String {
    example_in(defs, left, grid, false)
}

fn example_in(defs: &Defs, left: &str, grid: bool, upper: bool) -> String {
    let c: Vec<char> = left.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let mut used = 0;
    let mut last_glued = false;
    while i < c.len() {
        if c[i] != '?' {
            out.push(c[i]);
            i += 1;
            continue;
        }
        let mut j = i + 1;
        while j < c.len() && c[j].is_ascii_alphanumeric() {
            j += 1;
        }
        let name: String = c[i + 1..j].iter().collect();
        let mut ty = None;
        if j < c.len() && c[j] == ':' {
            let mut k = j + 1;
            while k < c.len() && c[k].is_ascii_alphanumeric() {
                k += 1;
            }
            ty = Some(c[j + 1..k].iter().collect::<String>());
            j = k;
        }
        let after_hole = used > 0 && out.ends_with(')') && i > 0 && c[i - 1].is_ascii_alphanumeric() && last_glued;
        let glued = out.chars().last().is_some_and(|p| p.is_alphanumeric() || p == '\'');
        let v = match ty.as_deref().and_then(|t| first_member(defs, t)) {
            Some(m) => m,
            None if name == "n" => "3".to_string(),
            None if grid && used == 0 => "(a, b; c, d)".to_string(),
            None if upper && used == 0 => "A".to_string(),
            None => ["x", "y", "z", "w"][used.min(3)].to_string(),
        };
        used += 1;
        last_glued = glued || after_hole;
        if after_hole {
            out.pop();
            out.push_str(&format!(", {v})"));
        } else if glued {
            out.push_str(&format!("({v})"));
        } else {
            out.push_str(&v);
        }
        i = j;
    }
    out
}

fn cell(s: &str) -> String {
    s.replace('|', "\\|")
}

pub fn std_page() -> String {
    let defs = Defs::std_with("", Box::new(functor_core_glyph::is_name));
    let mut out = String::from(
        "---\ntitle: The standard package\n---\n\nThis page is made from `core/std/math.fn` by `cargo test -p functor-core-paper --test reference` with `UPDATE=1`. Do not change it by hand.\n\nThe standard package is one file of `sym` and `type` lines. Your own lines with the same left side replace them.\n",
    );
    let mut table = false;
    for line in STD.lines() {
        let t = line.trim();
        if let Some(h) = t.strip_prefix("# ") {
            let (head, more) = match h.split_once(". ") {
                Some((a, b)) => (a, format!("{b}\n\n")),
                None => (h, String::new()),
            };
            out.push_str(&format!("\n# {head}\n\n{more}| Form | Meaning | Example | Drawn |\n|:--|:--|:--|:--|\n"));
            table = true;
            continue;
        }
        if !table {
            continue;
        }
        let (kind, rest) = match t.split_once(' ') {
            Some((k @ ("sym" | "type"), r)) => (k, r),
            _ => continue,
        };
        let (head, right) = match rest.split_once(" = ") {
            Some(x) => x,
            None => continue,
        };
        let (left, meaning) = match head.find(" \"") {
            Some(q) => (head[..q].trim(), head[q + 2..].trim_end_matches('"')),
            None => (head.trim(), ""),
        };
        if kind == "type" {
            let members: Vec<&str> = right.split(", ").collect();
            let shown = if members.len() > 8 { format!("{} and {} more", members[..8].join(", "), members.len() - 8) } else { members.join(", ") };
            out.push_str(&format!("| `type {}` | {} | {} | |\n", cell(left), cell(meaning), cell(&shown)));
            continue;
        }
        let ex = example_in(&defs, left, right.contains("grid"), right.contains("alphabet("));
        let short = defs.read(&ex);
        let ok = short.diags.is_empty() && {
            let (_, e) = functor_core_layout::svg(&defs.expand(&short), false);
            e.is_empty()
        };
        let (ex_cell, drawn) = if ok { (format!("`{}`", cell(&ex)), format!("${}$", ex)) } else { (String::new(), String::new()) };
        out.push_str(&format!("| `{}` | {} | {} | {} |\n", cell(left), cell(meaning), ex_cell, drawn));
    }
    out
}

pub fn glyph_page() -> String {
    let mut names: Vec<String> = functor_core_glyph::names().iter().map(|s| s.to_string()).collect();
    names.sort();
    let mut out = String::from(
        "---\ntitle: Glyph names\n---\n\nThis page is made from the glyph table by `cargo test -p functor-core-paper --test reference` with `UPDATE=1`. Do not change it by hand.\n\nEach name is one unit. Change a glyph with `.alphabet`, `.deform`, `.join`, `.clip` and `.fill`.\n\n| Name | Drawn | Name | Drawn | Name | Drawn |\n|:--|:--|:--|:--|:--|:--|\n",
    );
    let defs = Defs::std_with("", Box::new(functor_core_glyph::is_name));
    let shown: Vec<String> = names
        .into_iter()
        .filter(|n| {
            let s = defs.read(n);
            s.diags.is_empty() && functor_core_layout::svg(&defs.expand(&s), false).1.is_empty()
        })
        .collect();
    for row in shown.chunks(3) {
        let cells: Vec<String> = row.iter().map(|n| format!("`{n}` | ${n}$")).collect();
        let mut line = cells.join(" | ");
        for _ in row.len()..3 {
            line.push_str(" | |");
        }
        out.push_str(&format!("| {line} |\n"));
    }
    out
}
