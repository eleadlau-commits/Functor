pub mod refgen;

use std::cell::RefCell;
use std::rc::Rc;
use std::collections::HashMap;

use functor_core_layout as layout;
use functor_defs::{Defs, Level};

pub const BLOCKS: &[&str] = &[
    "theorem", "lemma", "corollary", "proposition", "definition", "example", "remark", "proof", "note", "figure", "quote",
];

pub const STYLES: &[&str] = &["quiet", "classic", "lecture", "compact", "board"];
const NUMBERED: &[&str] = &["theorem", "lemma", "corollary", "proposition", "definition", "example", "remark"];

#[derive(Clone, Debug, PartialEq)]
pub struct Diag {
    pub line: usize,
    pub error: bool,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Heading {
    pub level: usize,
    pub text: String,
    pub line: usize,
}

#[derive(Default)]
pub struct Paper {
    pub title: Option<String>,
    pub author: Option<String>,
    pub date: Option<String>,
    pub html: String,
    pub diags: Vec<Diag>,
    pub outline: Vec<Heading>,
    pub classes: String,
}

impl Paper {
    pub fn errors(&self) -> usize {
        self.diags.iter().filter(|d| d.error).count()
    }

    pub fn warnings(&self) -> usize {
        self.diags.iter().filter(|d| !d.error).count()
    }
}

enum Block {
    Heading { level: usize, number: String, text: String, label: Option<String>, line: usize },
    Para { text: String, line: usize },
    Display { rows: Vec<(String, usize)>, label: Option<String>, number: Option<usize>, line: usize },
    List { ordered: bool, items: Vec<(String, usize)>, line: usize },
    Quote { text: String, line: usize },
    Table { rows: Vec<Vec<String>>, aligns: Vec<char>, line: usize },
    Image { caption: String, src: String, label: Option<String>, number: usize, line: usize },
    Open { kind: String, title: String, label: Option<String>, number: Option<usize>, line: usize },
    Close,
    Rule,
    PageBreak,
}

struct Target {
    text: String,
    id: String,
}

struct Drawn {
    boxed: layout::LBox,
    rel_at: Option<f64>,
    breaks: Vec<f64>,
    diags: Vec<(bool, String)>,
    svg: std::cell::OnceCell<String>,
}

#[derive(Default)]
struct Memo {
    defs: String,
    old: HashMap<(String, bool), Rc<Drawn>>,
    new: HashMap<(String, bool), Rc<Drawn>>,
}

thread_local! {
    static MEMO: RefCell<Memo> = RefCell::new(Memo::default());
}

fn memo_start(defs: &str) {
    MEMO.with(|m| {
        let mut m = m.borrow_mut();
        if m.defs != defs {
            m.defs = defs.to_string();
            m.old.clear();
            m.new.clear();
        } else {
            let new = std::mem::take(&mut m.new);
            m.old = new;
        }
    });
}

fn memo_get(key: &(String, bool)) -> Option<Rc<Drawn>> {
    MEMO.with(|m| {
        let mut m = m.borrow_mut();
        let hit = m.new.get(key).cloned().or_else(|| m.old.get(key).cloned());
        if let Some(h) = &hit {
            m.new.insert(key.clone(), h.clone());
        }
        hit
    })
}

fn memo_put(key: (String, bool), d: Rc<Drawn>) {
    MEMO.with(|m| {
        m.borrow_mut().new.insert(key, d);
    });
}

struct Ctx {
    defs: Defs,
    lets: HashMap<String, String>,
    labels: HashMap<String, Target>,
    cites: Vec<String>,
    bib: HashMap<String, (String, usize)>,
    notes: Vec<String>,
    diags: Vec<Diag>,
    margin: bool,
    new_page: usize,
    unnumbered: Vec<String>,
}

fn is_name(w: &str) -> bool {
    functor_core_glyph::is_name(w)
}

fn split_cells(row: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut code = false;
    let mut it = row.strip_prefix('|').unwrap_or(row).chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\\' if it.peek() == Some(&'|') => {
                cur.push_str("\\|");
                it.next();
            }
            '`' => {
                code = !code;
                cur.push(c);
            }
            '|' if !code => cells.push(std::mem::take(&mut cur).trim().to_string()),
            _ => cur.push(c),
        }
    }
    if !cur.trim().is_empty() {
        cells.push(cur.trim().to_string());
    }
    cells
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn take_label(s: &str) -> (String, Option<String>) {
    let (t, l, _) = take_attrs(s);
    (t, l)
}

fn take_attrs(s: &str) -> (String, Option<String>, bool) {
    let t = s.trim_end();
    if t.ends_with('}') {
        if let Some(i) = t.rfind('{') {
            let inner = &t[i + 1..t.len() - 1];
            let mut label = None;
            let mut plain = false;
            let mut ok = !inner.trim().is_empty();
            for w in inner.split_whitespace() {
                if w == "-" {
                    plain = true;
                } else if let Some(l) = w.strip_prefix('#').filter(|l| !l.is_empty() && l.chars().all(label_char)) {
                    label = Some(l.to_string());
                } else {
                    ok = false;
                }
            }
            if ok {
                return (t[..i].trim_end().to_string(), label, plain);
            }
        }
    }
    (t.to_string(), None, false)
}

fn label_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, ':' | '_' | '-' | '.')
}

fn heading_level(t: &str) -> Option<usize> {
    let n = t.chars().take_while(|c| *c == '#').count();
    (1..=6).contains(&n).then_some(n).filter(|_| t[n..].starts_with(' '))
}

fn list_marker(t: &str) -> Option<(bool, usize)> {
    if t.starts_with("- ") {
        return Some((false, 2));
    }
    let d = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if d > 0 && t[d..].starts_with(". ") {
        return Some((true, d + 2));
    }
    None
}

fn is_def_line(t: &str) -> bool {
    t.starts_with("sym ") || t.starts_with("type ")
}

pub fn compile(src: &str) -> Paper {
    let lines: Vec<&str> = src.lines().collect();
    let mut paper = Paper::default();
    let mut i = 0;
    let mut style = "quiet".to_string();
    let mut notes = String::new();
    let mut new_page = 0;
    let mut unnumbered = Vec::new();
    let mut front_diags = Vec::new();
    if lines.first().map(|l| l.trim()) == Some("---") {
        i = 1;
        while i < lines.len() && lines[i].trim() != "---" {
            if let Some((k, v)) = lines[i].split_once(':') {
                let v = v.trim().to_string();
                match k.trim() {
                    "title" => paper.title = Some(v),
                    "author" => paper.author = Some(v),
                    "date" => paper.date = Some(v),
                    "style" if STYLES.contains(&v.as_str()) => style = v,
                    "style" => front_diags.push(Diag { line: i + 1, error: true, text: format!("`{v}` is not a style. Use one of: {}.", STYLES.join(", ")) }),
                    "notes" if v == "margin" || v == "end" => notes = v,
                    "notes" => front_diags.push(Diag { line: i + 1, error: true, text: "Write `notes: margin` or `notes: end`.".into() }),
                    "new_page" => match v.parse::<usize>() {
                        Ok(n) if n <= 6 => new_page = n,
                        _ => front_diags.push(Diag { line: i + 1, error: true, text: "Write `new_page: N`, where N is a heading level from 1 to 6, or 0 for none.".into() }),
                    },
                    "unnumbered" => {
                        for k in v.split(',').map(|k| k.trim()).filter(|k| !k.is_empty()) {
                            if NUMBERED.contains(&k) || k == "figure" || k == "headings" {
                                unnumbered.push(k.to_string());
                            } else {
                                front_diags.push(Diag { line: i + 1, error: true, text: format!("`{k}` has no numbers. Use: headings, figure, {}.", NUMBERED.join(", ")) });
                            }
                        }
                    }
                    _ => front_diags.push(Diag { line: i + 1, error: false, text: format!("`{}` is not a front matter key. It is not used.", k.trim()) }),
                }
            }
            i += 1;
        }
        i += 1;
    }
    let body_start = i;
    let mut def_text = String::new();
    let mut def_lines = Vec::new();
    let mut lets = HashMap::new();
    let mut bib = HashMap::new();
    let mut diags = front_diags;
    let mut seen_text = false;
    let mut in_display = false;
    for (n, l) in lines.iter().enumerate().skip(body_start) {
        let t = l.trim();
        if let Some(after) = t.strip_prefix("$$") {
            let one = t.len() > 4 && after.trim_end().contains("$$");
            if !one {
                in_display = !in_display;
            }
            seen_text = true;
            continue;
        }
        if in_display {
            continue;
        }
        if is_def_line(t) {
            if seen_text {
                diags.push(Diag {
                    line: n + 1,
                    error: false,
                    text: "A definition line counts for the whole file. Put it at the top, so readers see it first.".into(),
                });
            }
            def_text.push_str(t);
            def_text.push('\n');
            def_lines.push(n + 1);
        } else if let Some(rest) = t.strip_prefix("let ") {
            match rest.split_once(" = ") {
                Some((k, v)) if k.trim().chars().all(|c| c.is_alphanumeric() || c == '_') => {
                    lets.insert(k.trim().to_string(), v.trim().to_string());
                }
                _ => diags.push(Diag { line: n + 1, error: true, text: "Write a value as `let name = value`.".into() }),
            }
        } else if t.starts_with("[") && t.contains("]: ") && !t.starts_with("[@") {
            let (k, v) = t[1..].split_once("]: ").unwrap();
            bib.insert(k.to_string(), (v.to_string(), n + 1));
        } else if !t.is_empty() {
            seen_text = true;
        }
    }
    memo_start(&(if functor_defs::std_changed() { functor_defs::std_text() } else { String::new() } + "\u{0}" + &def_text));
    let defs = Defs::std_with(&def_text, Box::new(is_name));
    let offset = (functor_defs::std_text() + "\n").lines().count();
    for d in &defs.diags {
        let line = d
            .line
            .checked_sub(offset + 1)
            .and_then(|k| def_lines.get(k).copied())
            .unwrap_or(0);
        diags.push(Diag { line, error: true, text: d.text.clone() });
    }
    let margin = if notes.is_empty() { style == "quiet" || style == "lecture" } else { notes == "margin" };
    let mut cx = Ctx { defs, lets, labels: HashMap::new(), cites: Vec::new(), bib, notes: Vec::new(), diags, margin, new_page, unnumbered };
    let blocks = cx.blocks(&lines, body_start, &mut paper.outline);
    let mut html = String::new();
    if paper.title.is_some() || paper.author.is_some() {
        html.push_str("<header class=\"fn-head\">");
        if let Some(t) = &paper.title {
            html.push_str(&format!("<h1 class=\"fn-title\">{}</h1>", cx.inline(t, 0)));
        }
        let by: Vec<String> = [&paper.author, &paper.date].iter().filter_map(|x| x.as_ref().map(|s| esc(s))).collect();
        if !by.is_empty() {
            html.push_str(&format!("<p class=\"fn-by\">{}</p>", by.join(" · ")));
        }
        html.push_str("</header>");
    }
    for b in &blocks {
        cx.render(b, &mut html);
    }
    paper.classes = format!("fn-style-{style}{}", if margin && !cx.notes.is_empty() { " fn-has-notes" } else { "" });
    if !cx.notes.is_empty() && !cx.margin {
        html.push_str("<section class=\"fn-notes\"><ol>");
        for (k, n) in cx.notes.iter().enumerate() {
            html.push_str(&format!("<li id=\"fn-note-{}\">{}</li>", k + 1, n));
        }
        html.push_str("</ol></section>");
    }
    if !cx.cites.is_empty() {
        html.push_str("<section class=\"fn-refs\"><h2>References</h2><ol>");
        for k in cx.cites.clone() {
            let (t, line) = cx.bib.get(&k).cloned().unwrap_or_default();
            html.push_str(&format!("<li id=\"cite-{}\" data-line=\"{}\">{}</li>", esc(&k), line, cx.inline(&t, line)));
        }
        html.push_str("</ol></section>");
    }
    paper.html = html;
    cx.diags.sort_by_key(|d| d.line);
    paper.diags = cx.diags;
    paper
}

impl Ctx {
    fn blocks(&mut self, lines: &[&str], start: usize, outline: &mut Vec<Heading>) -> Vec<Block> {
        let mut out = Vec::new();
        let mut sec = [0usize; 6];
        let mut eq = 0;
        let mut thm = 0;
        let mut fig = 0;
        let mut open: Vec<usize> = Vec::new();
        let mut i = start;
        let skip = |t: &str| is_def_line(t) || t.starts_with("let ") || (t.starts_with('[') && t.contains("]: ") && !t.starts_with("[@"));
        while i < lines.len() {
            let raw = lines[i];
            let t = raw.trim();
            let line = i + 1;
            if t.is_empty() || skip(t) {
                i += 1;
                continue;
            }
            if let Some(level) = heading_level(t) {
                let (text, label, plain) = take_attrs(&t[level + 1..]);
                let plain = plain || self.unnumbered.iter().any(|k| k == "headings");
                let number = if plain {
                    String::new()
                } else {
                    sec[level - 1] += 1;
                    for s in sec.iter_mut().skip(level) {
                        *s = 0;
                    }
                    sec[..level].iter().map(|n| n.to_string()).collect::<Vec<_>>().join(".")
                };
                if let Some(l) = &label {
                    let shown = if plain { format!("“{}”", text) } else { format!("Section {number}") };
                    self.label(l, shown, format!("sec-{l}"), line);
                }
                if level <= self.new_page && !out.is_empty() && !matches!(out.last(), Some(Block::PageBreak)) {
                    out.push(Block::PageBreak);
                }
                outline.push(Heading { level, text: text.clone(), line });
                out.push(Block::Heading { level, number, text, label, line });
                i += 1;
                continue;
            }
            if t == "---" {
                out.push(Block::Rule);
                i += 1;
                continue;
            }
            if t == "===" {
                out.push(Block::PageBreak);
                i += 1;
                continue;
            }
            if let Some(rest) = t.strip_prefix(":::") {
                let rest = rest.trim();
                if rest.is_empty() {
                    if open.pop().is_none() {
                        self.diags.push(Diag { line, error: true, text: "This `:::` closes no block.".into() });
                    } else {
                        out.push(Block::Close);
                    }
                    i += 1;
                    continue;
                }
                let (head, label, plain) = take_attrs(rest);
                let (kind, title) = match head.split_once(' ') {
                    Some((k, t)) => (k.to_string(), t.trim().to_string()),
                    None => (head.clone(), String::new()),
                };
                if !BLOCKS.contains(&kind.as_str()) {
                    self.diags.push(Diag {
                        line,
                        error: true,
                        text: format!("`{kind}` is not a block. Use one of: {}.", BLOCKS.join(", ")),
                    });
                }
                let plain = plain || self.unnumbered.contains(&kind);
                let number = if plain {
                    None
                } else if NUMBERED.contains(&kind.as_str()) {
                    thm += 1;
                    Some(thm)
                } else if kind == "figure" {
                    fig += 1;
                    Some(fig)
                } else {
                    None
                };
                if let Some(l) = &label {
                    let shown = match number {
                        Some(n) => format!("{} {n}", capital(&kind)),
                        None if !title.is_empty() => title.clone(),
                        None => capital(&kind),
                    };
                    self.label(l, shown, format!("blk-{l}"), line);
                }
                open.push(line);
                out.push(Block::Open { kind, title, label, number, line });
                i += 1;
                continue;
            }
            if let Some(after) = t.strip_prefix("$$") {
                let inner = after.trim_end();
                let mut rows = Vec::new();
                let mut label = None;
                if let Some(end) = inner.find("$$") {
                    let (rest, l) = take_label(&inner[end + 2..]);
                    if !rest.trim().is_empty() {
                        self.diags.push(Diag { line, error: false, text: "Text after `$$` is not shown.".into() });
                    }
                    label = l;
                    rows.push((inner[..end].trim().to_string(), line));
                    i += 1;
                } else {
                    i += 1;
                    let mut closed = false;
                    while i < lines.len() {
                        let u = lines[i].trim();
                        if let Some(after) = u.strip_prefix("$$") {
                            label = take_label(after).1;
                            closed = true;
                            i += 1;
                            break;
                        }
                        if !u.is_empty() {
                            rows.push((u.to_string(), i + 1));
                        }
                        i += 1;
                    }
                    if !closed {
                        self.diags.push(Diag { line, error: true, text: "This `$$` has no closing `$$`.".into() });
                    }
                }
                let number = label.as_ref().map(|l| {
                    eq += 1;
                    self.label(l, format!("({eq})"), format!("eq-{l}"), line);
                    eq
                });
                out.push(Block::Display { rows, label, number, line });
                continue;
            }
            if let Some(rest) = t.strip_prefix("![") {
                if let Some((cap, tail)) = rest.split_once("](") {
                    if let Some((src, after)) = tail.split_once(')') {
                        fig += 1;
                        let label = take_label(after).1;
                        if let Some(l) = &label {
                            self.label(l, format!("Figure {fig}"), format!("fig-{l}"), line);
                        }
                        out.push(Block::Image { caption: cap.to_string(), src: src.to_string(), label, number: fig, line });
                        i += 1;
                        continue;
                    }
                }
            }
            if t.starts_with('|') {
                let mut rows = Vec::new();
                let mut aligns = Vec::new();
                while i < lines.len() && lines[i].trim().starts_with('|') {
                    let cells = split_cells(lines[i].trim());
                    if cells.iter().all(|c| !c.is_empty() && c.chars().all(|ch| matches!(ch, '-' | ':'))) {
                        aligns = cells
                            .iter()
                            .map(|c| match (c.starts_with(':'), c.ends_with(':')) {
                                (true, true) => 'c',
                                (false, true) => 'r',
                                _ => 'l',
                            })
                            .collect();
                    } else {
                        rows.push(cells);
                    }
                    i += 1;
                }
                out.push(Block::Table { rows, aligns, line });
                continue;
            }
            if let Some((ordered, _)) = list_marker(t) {
                let mut items: Vec<(String, usize)> = Vec::new();
                while i < lines.len() {
                    let u = lines[i].trim();
                    match list_marker(u) {
                        Some((o, w)) if o == ordered => items.push((u[w..].to_string(), i + 1)),
                        None if !u.is_empty() && lines[i].starts_with("  ") && !items.is_empty() => {
                            let last = items.last_mut().unwrap();
                            last.0.push(' ');
                            last.0.push_str(u);
                        }
                        _ => break,
                    }
                    i += 1;
                }
                out.push(Block::List { ordered, items, line });
                continue;
            }
            if t.starts_with("> ") || t == ">" {
                let mut text = String::new();
                while i < lines.len() && (lines[i].trim().starts_with("> ") || lines[i].trim() == ">") {
                    text.push_str(lines[i].trim().trim_start_matches('>').trim());
                    text.push(' ');
                    i += 1;
                }
                out.push(Block::Quote { text: text.trim().to_string(), line });
                continue;
            }
            let mut text = String::new();
            while i < lines.len() {
                let u = lines[i].trim();
                if u.is_empty()
                    || skip(u)
                    || heading_level(u).is_some()
                    || u.starts_with(":::")
                    || u == "==="
                    || u.starts_with("$$")
                    || (u.starts_with('|') && text.is_empty())
                    || (list_marker(u).is_some() && text.is_empty())
                {
                    break;
                }
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(u);
                i += 1;
            }
            out.push(Block::Para { text, line });
        }
        for l in open {
            self.diags.push(Diag { line: l, error: true, text: "This block has no closing `:::`.".into() });
        }
        out
    }

    fn label(&mut self, l: &str, text: String, id: String, line: usize) {
        if self.labels.contains_key(l) {
            self.diags.push(Diag { line, error: true, text: format!("The label `{l}` is used twice.") });
            return;
        }
        self.labels.insert(l.to_string(), Target { text, id });
    }

    fn drawn(&mut self, src: &str, display: bool, line: usize) -> Rc<Drawn> {
        let key = (src.to_string(), display);
        let d = memo_get(&key).unwrap_or_else(|| {
            let short = self.defs.read(src);
            let mut diags: Vec<(bool, String)> = short
                .diags
                .iter()
                .map(|d| {
                    let at = src.get(d.span.start..d.span.end).unwrap_or("");
                    (d.level == Level::Error, if at.is_empty() { d.text.clone() } else { format!("{} [{}]", d.text, at) })
                })
                .collect();
            let long = self.defs.expand(&short);
            let out = layout::layout(&long, display);
            diags.extend(out.errors.into_iter().map(|e| (true, e)));
            let d = Rc::new(Drawn { boxed: out.boxed, rel_at: out.rel_at, breaks: out.breaks, diags, svg: Default::default() });
            memo_put(key, d.clone());
            d
        });
        for (error, text) in &d.diags {
            self.diags.push(Diag { line, error: *error, text: text.clone() });
        }
        d
    }

    fn math(&mut self, src: &str, display: bool, line: usize) -> (layout::LBox, Option<f64>) {
        let d = self.drawn(src, display, line);
        (d.boxed.clone(), d.rel_at)
    }

    fn math_html(&mut self, src: &str, display: bool, line: usize) -> String {
        let d = self.drawn(src, display, line);
        let svg = d.svg.get_or_init(|| {
            if !display && !d.breaks.is_empty() && d.boxed.w > 4000.0 {
                layout::render_pieces(&d.boxed, &d.breaks).join("<wbr>")
            } else {
                layout::render(&d.boxed, display)
            }
        });
        format!(
            "<span class=\"fn-m\" data-src=\"{}\" data-line=\"{line}\">{}</span>",
            esc(src),
            svg
        )
    }

    fn inline(&mut self, s: &str, line: usize) -> String {
        let c: Vec<char> = s.chars().collect();
        let mut out = String::new();
        let mut i = 0;
        let mut bold = false;
        let mut ital = false;
        while i < c.len() {
            let ch = c[i];
            let at = |p: &str| p.chars().enumerate().all(|(k, x)| c.get(i + k) == Some(&x));
            if ch == '\\' && i + 1 < c.len() && "$*`@[{\\|".contains(c[i + 1]) {
                out.push_str(&esc(&c[i + 1].to_string()));
                i += 2;
                continue;
            }
            if ch == '$' {
                if let Some(end) = c[i + 1..].iter().position(|x| *x == '$') {
                    let m: String = c[i + 1..i + 1 + end].iter().collect();
                    out.push_str(&self.math_html(m.trim(), false, line));
                    i += end + 2;
                    continue;
                }
                self.diags.push(Diag { line, error: true, text: "This `$` has no closing `$`.".into() });
            }
            if ch == '`' {
                if let Some(end) = c[i + 1..].iter().position(|x| *x == '`') {
                    let m: String = c[i + 1..i + 1 + end].iter().collect();
                    out.push_str(&format!("<code>{}</code>", esc(&m)));
                    i += end + 2;
                    continue;
                }
            }
            if at("**") {
                out.push_str(if bold { "</strong>" } else { "<strong>" });
                bold = !bold;
                i += 2;
                continue;
            }
            if ch == '*' {
                out.push_str(if ital { "</em>" } else { "<em>" });
                ital = !ital;
                i += 1;
                continue;
            }
            if at("^[") {
                if let Some(end) = find_close(&c, i + 1) {
                    let note: String = c[i + 2..end].iter().collect();
                    let body = self.inline(&note, line);
                    self.notes.push(body);
                    let k = self.notes.len();
                    if self.margin {
                        out.push_str(&format!("<sup class=\"fn-note\">{k}</sup><span class=\"fn-side\" id=\"fn-note-{k}\"><b>{k}</b> {}</span>", self.notes[k - 1]));
                    } else {
                        out.push_str(&format!("<sup class=\"fn-note\"><a href=\"#fn-note-{k}\">{k}</a></sup>"));
                    }
                    i = end + 1;
                    continue;
                }
            }
            if at("[@") {
                if let Some(end) = c[i..].iter().position(|x| *x == ']') {
                    let inner: String = c[i + 1..i + end].iter().collect();
                    let mut nums = Vec::new();
                    for k in inner.split(';') {
                        let k = k.trim().trim_start_matches('@').to_string();
                        if !self.bib.contains_key(&k) {
                            self.diags.push(Diag {
                                line,
                                error: true,
                                text: format!("No reference `{k}`. Add a line `[{k}]: Author, Title, Year.`"),
                            });
                            nums.push("?".to_string());
                            continue;
                        }
                        let n = match self.cites.iter().position(|x| *x == k) {
                            Some(p) => p + 1,
                            None => {
                                self.cites.push(k.clone());
                                self.cites.len()
                            }
                        };
                        nums.push(format!("<a href=\"#cite-{}\">{n}</a>", esc(&k)));
                    }
                    out.push_str(&format!("<span class=\"fn-cite\">[{}]</span>", nums.join(", ")));
                    i += end + 1;
                    continue;
                }
            }
            if ch == '[' {
                let rest: String = c[i..].iter().collect();
                if let Some(mid) = rest.find("](") {
                    if let Some(end) = rest[mid..].find(')') {
                        let text = &rest[1..mid];
                        let url = &rest[mid + 2..mid + end];
                        let t = self.inline(text, line);
                        out.push_str(&format!("<a href=\"{}\">{t}</a>", esc(url)));
                        i += rest[..mid + end + 1].chars().count();
                        continue;
                    }
                }
            }
            if ch == '@' && i + 1 < c.len() && c[i + 1].is_ascii_alphanumeric() && (i == 0 || !c[i - 1].is_alphanumeric()) {
                let mut j = i + 1;
                while j < c.len() && label_char(c[j]) {
                    j += 1;
                }
                while j > i + 1 && c[j - 1] == '.' {
                    j -= 1;
                }
                let l: String = c[i + 1..j].iter().collect();
                match self.labels.get(&l) {
                    Some(t) => out.push_str(&format!("<a class=\"fn-ref\" href=\"#{}\">{}</a>", t.id, esc(&t.text))),
                    None => {
                        self.diags.push(Diag { line, error: true, text: format!("No label `{l}`.") });
                        out.push_str(&format!("<span class=\"fn-bad\">@{}</span>", esc(&l)));
                    }
                }
                i = j;
                continue;
            }
            if ch == '{' {
                if let Some(end) = c[i..].iter().position(|x| *x == '}') {
                    let k: String = c[i + 1..i + end].iter().collect();
                    if let Some(v) = self.lets.get(&k).cloned() {
                        out.push_str(&self.inline(&v, line));
                        i += end + 1;
                        continue;
                    }
                    if !k.is_empty() && k.chars().all(|x| x.is_alphanumeric() || x == '_') {
                        self.diags.push(Diag { line, error: true, text: format!("No value `{k}`. Add a line `let {k} = ...`.") });
                    }
                }
            }
            if ch == '\n' {
                out.push(' ');
                i += 1;
                continue;
            }
            match ch {
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '&' => out.push_str("&amp;"),
                '"' => out.push_str("&quot;"),
                _ => out.push(ch),
            }
            i += 1;
        }
        if bold {
            out.push_str("</strong>");
            self.diags.push(Diag { line, error: false, text: "A `**` has no closing `**`.".into() });
        }
        if ital {
            out.push_str("</em>");
            self.diags.push(Diag { line, error: false, text: "A `*` has no closing `*`.".into() });
        }
        out
    }

    fn render(&mut self, b: &Block, html: &mut String) {
        match b {
            Block::Heading { level, number, text, label, line } => {
                let id = label.as_ref().map(|l| format!(" id=\"sec-{l}\"")).unwrap_or_default();
                let t = self.inline(text, *line);
                let h = (*level + 1).min(6);
                let num = if number.is_empty() { String::new() } else { format!("<span class=\"fn-num\">{number}</span> ") };
                html.push_str(&format!("<h{h}{id} data-line=\"{line}\">{num}{t}</h{h}>"));
            }
            Block::Para { text, line } => {
                let t = self.inline(text, *line);
                html.push_str(&format!("<p data-line=\"{line}\">{t}</p>"));
            }
            Block::Display { rows, label, number, line } => {
                let mut boxes = Vec::new();
                for (r, l) in rows {
                    boxes.push(self.math(r, true, *l));
                }
                let b = layout::stack(boxes);
                let id = label.as_ref().map(|l| format!(" id=\"eq-{l}\"")).unwrap_or_default();
                let num = number.map(|n| format!("<span class=\"fn-eqno\">({n})</span>")).unwrap_or_default();
                let src: Vec<&str> = rows.iter().map(|r| r.0.as_str()).collect();
                html.push_str(&format!(
                    "<div class=\"fn-display\"{id} data-line=\"{line}\" data-src=\"{}\">{}{num}</div>",
                    esc(&src.join("\n")),
                    layout::render(&b, true)
                ));
            }
            Block::List { ordered, items, line } => {
                let tag = if *ordered { "ol" } else { "ul" };
                html.push_str(&format!("<{tag} data-line=\"{line}\">"));
                for (t, l) in items {
                    let t = self.inline(t, *l);
                    html.push_str(&format!("<li data-line=\"{l}\">{t}</li>"));
                }
                html.push_str(&format!("</{tag}>"));
            }
            Block::Quote { text, line } => {
                let t = self.inline(text, *line);
                html.push_str(&format!("<blockquote data-line=\"{line}\">{t}</blockquote>"));
            }
            Block::Table { rows, aligns, line } => {
                html.push_str(&format!("<table data-line=\"{line}\">"));
                for (k, r) in rows.iter().enumerate() {
                    html.push_str("<tr>");
                    for (j, c) in r.iter().enumerate() {
                        let tag = if k == 0 && rows.len() > 1 { "th" } else { "td" };
                        let al = match aligns.get(j) {
                            Some('c') => " style=\"text-align:center\"",
                            Some('r') => " style=\"text-align:right\"",
                            _ => "",
                        };
                        let t = self.inline(c, *line + k);
                        html.push_str(&format!("<{tag}{al}>{t}</{tag}>"));
                    }
                    html.push_str("</tr>");
                }
                html.push_str("</table>");
            }
            Block::Image { caption, src, label, number, line } => {
                let id = label.as_ref().map(|l| format!(" id=\"fig-{l}\"")).unwrap_or_default();
                let cap = self.inline(caption, *line);
                html.push_str(&format!(
                    "<figure{id} data-line=\"{line}\"><img src=\"{}\" alt=\"{}\"><figcaption><b>Figure {number}.</b> {cap}</figcaption></figure>",
                    esc(src),
                    esc(caption)
                ));
            }
            Block::Open { kind, title, label, number, line } => {
                let id = label.as_ref().map(|l| format!(" id=\"blk-{l}\"")).unwrap_or_default();
                let t = if title.is_empty() { String::new() } else { format!(" ({})", self.inline(title, *line)) };
                let n = number.map(|n| format!(" {n}")).unwrap_or_default();
                let head = match kind.as_str() {
                    "quote" => String::new(),
                    "figure" => format!("<div class=\"fn-blk-head\">Figure{n}.{}</div>", if title.is_empty() { String::new() } else { format!(" {}", self.inline(title, *line)) }),
                    _ => format!("<div class=\"fn-blk-head\">{}{n}{t}.</div>", capital(kind)),
                };
                html.push_str(&format!("<div class=\"fn-blk fn-{kind}\"{id} data-line=\"{line}\">{head}"));
            }
            Block::Close => html.push_str("</div>"),
            Block::Rule => html.push_str("<hr>"),
            Block::PageBreak => html.push_str("<div class=\"fn-pagebreak\"></div>"),
        }
    }
}

fn find_close(c: &[char], open: usize) -> Option<usize> {
    let mut depth = 0;
    for (k, ch) in c.iter().enumerate().skip(open) {
        match ch {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(k);
                }
            }
            _ => {}
        }
    }
    None
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
