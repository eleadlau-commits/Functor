mod layout;

pub use layout::{glyph, layout, Before, Cont, Kind, Layout, Stop};

use functor_units::{outline, parse, print, to_json, Diag, Names, Parsed};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caret {
    pub offset: usize,
    pub depth: usize,
}

#[derive(Clone)]
struct Snap {
    text: String,
    caret: Caret,
}

pub struct Editor {
    names: Names,
    text: String,
    caret: Caret,
    run: Option<usize>,
    undo: Vec<Snap>,
    redo: Vec<Snap>,
    parsed: Parsed,
    stops: Vec<Stop>,
}

pub const VIEW_BOXES: u32 = 1;
pub const VIEW_SOURCE: u32 = 2;
pub const VIEW_TREE: u32 = 4;

fn word(c: char) -> bool {
    c.is_ascii_alphanumeric()
}

fn closer(open: char) -> char {
    match open {
        '(' => ')',
        '[' => ']',
        _ => '}',
    }
}

fn jstr(s: &str) -> String {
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

impl Default for Editor {
    fn default() -> Self {
        Self::new("")
    }
}

impl Editor {
    pub fn new(text: &str) -> Self {
        let names = Names::basic();
        let parsed = parse(text, &names);
        let mut e = Editor {
            names,
            text: text.to_string(),
            caret: Caret {
                offset: text.len(),
                depth: 0,
            },
            run: None,
            undo: Vec::new(),
            redo: Vec::new(),
            parsed,
            stops: Vec::new(),
        };
        e.refresh();
        e.caret = e
            .stops
            .last()
            .map(|s| Caret {
                offset: s.offset,
                depth: s.depth,
            })
            .unwrap_or(e.caret);
        e
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn caret(&self) -> Caret {
        self.caret
    }

    pub fn stops(&self) -> &[Stop] {
        &self.stops
    }

    pub fn diags(&self) -> &[Diag] {
        &self.parsed.diags
    }

    pub fn canonical(&self) -> String {
        print(&self.parsed.row)
    }

    pub fn outline(&self) -> String {
        outline(&self.parsed.row)
    }

    pub fn tree_json(&self) -> String {
        to_json(&self.parsed.row, &self.parsed.diags)
    }

    pub fn names_add(&mut self, list: &str) {
        for n in list.split(|c: char| !c.is_ascii_alphanumeric()) {
            if !n.is_empty() {
                self.names.add(n);
            }
        }
        self.refresh();
        self.settle();
    }

    fn refresh(&mut self) {
        self.parsed = parse(&self.text, &self.names);
        self.stops = layout(
            &self.text,
            &self.parsed.row,
            &self.parsed.diags,
            false,
            None,
        )
        .stops;
    }

    fn settle(&mut self) {
        self.caret = self.nearest(self.caret.offset, self.caret.depth);
    }

    fn nearest(&self, offset: usize, depth: usize) -> Caret {
        let mut best: Option<(usize, usize, &Stop)> = None;
        for s in &self.stops {
            let d = s.offset.abs_diff(offset);
            let dd = s.depth.abs_diff(depth);
            let key = (d, dd);
            if best.map(|b| key < (b.0, b.1)).unwrap_or(true) {
                best = Some((d, dd, s));
            }
        }
        match best {
            Some((_, _, s)) => Caret {
                offset: s.offset,
                depth: s.depth,
            },
            None => Caret {
                offset: 0,
                depth: 0,
            },
        }
    }

    pub fn index(&self) -> usize {
        self.stops
            .iter()
            .position(|s| s.offset == self.caret.offset && s.depth == self.caret.depth)
            .unwrap_or(0)
    }

    fn stop(&self) -> Stop {
        self.stops[self.index()]
    }

    fn snap(&mut self) {
        self.undo.push(Snap {
            text: self.text.clone(),
            caret: self.caret,
        });
        if self.undo.len() > 500 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn splice(&mut self, start: usize, end: usize, with: &str) {
        self.text.replace_range(start..end, with);
        self.refresh();
    }

    fn go(&mut self, offset: usize, depth: usize) {
        self.caret = self.nearest(offset, depth);
    }

    pub fn set_text(&mut self, text: &str) {
        if text == self.text {
            return;
        }
        self.snap();
        self.text = text.to_string();
        self.run = None;
        self.refresh();
        self.settle();
    }

    pub fn click(&mut self, k: usize) {
        if let Some(s) = self.stops.get(k) {
            self.caret = Caret {
                offset: s.offset,
                depth: s.depth,
            };
            self.run = None;
        }
    }

    pub fn key(&mut self, key: &str) {
        match key {
            "AltArrowLeft" => self.hop(false),
            "AltArrowRight" => self.hop(true),
            "CtrlArrowLeft" => self.jump(false),
            "CtrlArrowRight" => self.jump(true),
            "ArrowLeft" => self.step(-1),
            "ArrowRight" => self.step(1),
            "Home" => self.edge(false),
            "End" => self.edge(true),
            "Backspace" => self.backspace(),
            "Undo" => self.undo(),
            "Redo" => self.redo(),
            _ => {
                let mut cs = key.chars();
                if let (Some(c), None) = (cs.next(), cs.next()) {
                    self.type_char(c);
                }
            }
        }
    }

    pub fn type_str(&mut self, s: &str) {
        for c in s.chars() {
            self.type_char(c);
        }
    }

    fn step(&mut self, dir: i32) {
        let i = self.index() as i32 + dir;
        if i >= 0 && (i as usize) < self.stops.len() {
            let s = self.stops[i as usize];
            self.caret = Caret {
                offset: s.offset,
                depth: s.depth,
            };
        }
        self.run = None;
    }

    fn is_box(&self, s: &Stop) -> bool {
        if matches!(s.cont, Cont::Text { .. }) {
            return false;
        }
        if s.before.is_none() && s.next.is_none() {
            return true;
        }
        match s.next {
            Some(n) => {
                let t = &self.text[n..];
                t.starts_with('?')
                    || (t.starts_with("nil")
                        && !t[3..].starts_with(|c: char| c.is_ascii_alphanumeric()))
            }
            None => false,
        }
    }

    fn hop(&mut self, forward: bool) {
        let i = self.index();
        let cur = self.stops[i];
        let same = |t: &Stop| t.depth == cur.depth && t.row == cur.row && t.cont == cur.cont;
        let found = if forward {
            (i + 1..self.stops.len()).find(|&k| same(&self.stops[k]))
        } else {
            (0..i).rev().find(|&k| same(&self.stops[k]))
        };
        match found {
            Some(k) => {
                let s = self.stops[k];
                self.caret = Caret {
                    offset: s.offset,
                    depth: s.depth,
                };
                self.run = None;
            }
            None => self.step(if forward { 1 } else { -1 }),
        }
    }

    fn jump(&mut self, forward: bool) {
        let i = self.index();
        let found = if forward {
            (i + 1..self.stops.len()).find(|&k| self.is_box(&self.stops[k]))
        } else {
            (0..i).rev().find(|&k| self.is_box(&self.stops[k]))
        };
        if let Some(k) = found {
            let s = self.stops[k];
            self.caret = Caret {
                offset: s.offset,
                depth: s.depth,
            };
        }
        self.run = None;
    }

    fn edge(&mut self, end: bool) {
        let cur = self.stop();
        let mut pick = self
            .stops
            .iter()
            .filter(|s| s.depth == cur.depth && s.row == cur.row && s.cont == cur.cont);
        let s = if end { pick.next_back() } else { pick.next() };
        if let Some(s) = s {
            self.caret = Caret {
                offset: s.offset,
                depth: s.depth,
            };
        }
        self.run = None;
    }

    fn undo(&mut self) {
        if let Some(s) = self.undo.pop() {
            self.redo.push(Snap {
                text: self.text.clone(),
                caret: self.caret,
            });
            self.text = s.text;
            self.refresh();
            self.caret = s.caret;
            self.settle();
            self.run = None;
        }
    }

    fn redo(&mut self) {
        if let Some(s) = self.redo.pop() {
            self.undo.push(Snap {
                text: self.text.clone(),
                caret: self.caret,
            });
            self.text = s.text;
            self.refresh();
            self.caret = s.caret;
            self.settle();
            self.run = None;
        }
    }

    fn prev_char(&self, at: usize) -> Option<char> {
        self.text[..at].chars().next_back()
    }

    fn next_char(&self, at: usize) -> Option<char> {
        self.text[at..].chars().next()
    }

    fn type_char(&mut self, c: char) {
        let before = self.text.clone();
        self.snap();
        let keep_run = self.insert(c);
        if !keep_run {
            self.run = None;
        }
        if self.text == before {
            self.undo.pop();
        }
    }

    fn insert(&mut self, c: char) -> bool {
        let s = self.stop();
        let at = s.offset;
        let depth = s.depth;
        if let Cont::Text { unit } = s.cont {
            if c == '"' {
                self.go(unit.end, depth - 1);
                return false;
            }
            let mut b = [0u8; 4];
            self.splice(at, at, c.encode_utf8(&mut b));
            self.go(at + c.len_utf8(), depth);
            return false;
        }
        if c == '\n' || c == '\t' {
            return false;
        }
        if let Cont::Slot {
            owner,
            grouped: false,
            ..
        } = s.cont
        {
            if c == ' ' {
                self.go(owner.end, depth - 1);
                return false;
            }
            if (c == '_' || c == '^') && s.before.is_some() && s.next.is_none() {
                self.go(owner.end, depth - 1);
                return self.insert(c);
            }
            if s.row.end > s.row.start {
                self.splice(s.row.end, s.row.end, ")");
                self.splice(s.row.start, s.row.start, "(");
                if self.run == Some(at) {
                    self.run = Some(at + 1);
                }
                self.go(at + 1, depth);
                return self.insert(c);
            }
        }
        if matches!(c, ')' | ']' | '}') && self.next_char(at) == Some(c) && s.next.is_none() {
            let out = match s.cont {
                Cont::Bracket { unit, .. } => Some(unit.end),
                Cont::Slot { end, .. } => Some(end),
                Cont::Arg { op, .. } => Some(op.end),
                _ => None,
            };
            if out.is_some() {
                let owner_end = self
                    .stops
                    .iter()
                    .filter(|t| t.depth + 1 == depth && t.offset > at)
                    .map(|t| t.offset)
                    .min()
                    .unwrap_or(at + 1);
                self.go(owner_end, depth - 1);
                return false;
            }
        }
        if c == '_' || c == '^' {
            if let Some(b) = s.before {
                let has = if c == '_' { b.has_sub } else { b.has_sup };
                if has {
                    let inner = self
                        .stops
                        .iter()
                        .filter(|t| t.depth == depth + 1 && t.offset >= b.span.start && t.offset <= b.span.end)
                        .filter(|t| matches!(t.cont, Cont::Slot { mark, .. } if self.text.as_bytes()[mark] == c as u8))
                        .map(|t| t.offset)
                        .max();
                    if let Some(o) = inner {
                        self.go(o, depth + 1);
                    }
                    return false;
                }
            }
        }
        let at = self.ins_point(&s);
        let mut pre = String::new();
        let mut post = String::new();
        let p = self.prev_char(at);
        let n = self.next_char(at);
        let open_run = self.run == Some(at);
        if c == ' ' {
            self.splice(at, at, " ");
            self.go(at + 1, depth);
            return false;
        }
        if word(c) {
            if let Some(p) = p {
                if (word(p) || p == '?') && !open_run {
                    pre.push(' ');
                }
            }
            if let Some(n) = n {
                if word(n) || n == '?' || n == '"' {
                    post.push(' ');
                }
            }
        } else if c == '?' || c == '"' || matches!(c, '(' | '[' | '{') {
            if let Some(p) = p {
                if c == '?' && (word(p) || p == '?') {
                    pre.push(' ');
                }
            }
        }
        if let Some(n) = n {
            if s.next == Some(at)
                && matches!(n, '.' | '_' | '^')
                && c != '.'
                && c != '_'
                && c != '^'
            {
                post.push(' ');
            }
        }
        let body: String = match c {
            '(' | '[' | '{' => format!("{c}{}", closer(c)),
            '"' => "\"\"".into(),
            _ => c.to_string(),
        };
        let ins = format!("{pre}{body}{post}");
        self.splice(at, at, &ins);
        let land = at + pre.len() + c.len_utf8();
        match c {
            '(' | '[' | '{' | '"' | '_' | '^' => self.go(land, depth + 1),
            _ => self.go(land, depth),
        }
        if word(c) || c == '?' || c == '.' {
            self.run = Some(self.caret.offset);
            true
        } else {
            false
        }
    }

    fn ins_point(&self, s: &Stop) -> usize {
        if s.before.is_none() {
            return s.offset;
        }
        let limit = s.next.unwrap_or(self.text.len());
        let mut i = s.offset;
        while i < limit && self.text.as_bytes()[i] == b' ' {
            i += 1;
        }
        i
    }

    fn backspace(&mut self) {
        self.snap();
        let before = self.text.clone();
        let keep = self.erase();
        if !keep {
            self.run = None;
        }
        if self.text == before {
            self.undo.pop();
        }
    }

    fn erase(&mut self) -> bool {
        let s = self.stop();
        let at = s.offset;
        let depth = s.depth;
        if let Cont::Text { unit } = s.cont {
            if at > unit.start + 1 {
                let len = self.prev_char(at).map(|c| c.len_utf8()).unwrap_or(1);
                self.splice(at - len, at, "");
                self.go(at - len, depth);
            } else if unit.end == unit.start + 2 {
                self.remove(unit.start, unit.end, depth - 1);
            } else {
                self.go(unit.start, depth - 1);
            }
            return false;
        }
        let ins = self.ins_point(&s);
        if ins > at {
            self.splice(ins - 1, ins, "");
            self.go(at, depth);
            return false;
        }
        if let (Cont::Bracket { empty: false, .. }, None, None) = (s.cont, s.before, s.next) {
            let head = self.text[..at].trim_end_matches(' ');
            if head.ends_with(',') || head.ends_with(';') {
                let sep = head.len() - 1;
                self.splice(sep, at, "");
                self.go(sep, depth);
                return false;
            }
        }
        match s.before {
            None => {
                match s.cont {
                    Cont::Slot {
                        mark, end, owner, ..
                    } if s.row.start == s.row.end && s.next.is_none() => {
                        self.splice(mark, end, "");
                        let _ = owner;
                        self.go(mark, depth - 1);
                    }
                    Cont::Bracket { unit, empty: true } => {
                        self.remove(unit.start, unit.end, depth - 1);
                    }
                    Cont::Arg {
                        op,
                        only_empty: true,
                    } => {
                        let open = self.text[op.start..op.end]
                            .find('(')
                            .map(|i| op.start + i)
                            .unwrap_or(op.end);
                        self.splice(open, op.end, "");
                        self.go(open, depth - 1);
                    }
                    Cont::Top => {}
                    _ => self.step(-1),
                }
                false
            }
            Some(b) => match b.kind {
                Kind::Open => {
                    self.step(-1);
                    false
                }
                Kind::ChainOp(op) => {
                    self.splice(op.start, op.end, "");
                    self.go(op.start, depth);
                    false
                }
                Kind::Number => {
                    self.splice(b.span.end - 1, b.span.end, "");
                    self.go(b.span.end - 1, depth);
                    self.run == Some(at)
                }
                Kind::Leaf => {
                    let was_run = self.run == Some(at) && b.letter;
                    self.remove(b.span.start, b.span.end, depth);
                    if was_run && self.prev_char(self.caret.offset).map(word).unwrap_or(false) {
                        self.run = Some(self.caret.offset);
                        return true;
                    }
                    false
                }
            },
        }
    }

    fn remove(&mut self, start: usize, end: usize, depth: usize) {
        let mut start = start;
        let after = self.next_char(end);
        let lead_space = self.prev_char(start).map(|c| c == ' ').unwrap_or(false);
        if lead_space
            && after
                .map(|c| c == ' ' || matches!(c, ')' | ']' | '}' | ',' | ';'))
                .unwrap_or(true)
        {
            while self.prev_char(start) == Some(' ') {
                start -= 1;
            }
        }
        let p = self.prev_char(start);
        let joint = match (p, after) {
            (Some(p), Some(n)) => {
                (word(p) || p == '?') && (word(n) || n == '?')
                    || (!p.is_whitespace()
                        && !matches!(p, '(' | '[' | '{' | ',' | ';')
                        && matches!(n, '.' | '_' | '^'))
            }
            _ => false,
        };
        self.splice(start, end, if joint { " " } else { "" });
        self.go(start, depth);
    }

    pub fn view(&self, flags: u32) -> String {
        let mut o = String::from("{");
        o.push_str(&format!(
            "\"caret\":{{\"offset\":{},\"depth\":{},\"index\":{}}},\"undo\":{},\"redo\":{}",
            self.caret.offset,
            self.caret.depth,
            self.index(),
            self.undo.len(),
            self.redo.len()
        ));
        if flags & VIEW_BOXES != 0 {
            let l = layout(
                &self.text,
                &self.parsed.row,
                &self.parsed.diags,
                true,
                Some((self.caret.offset, self.caret.depth)),
            );
            o.push_str(&format!(",\"html\":{}", jstr(&l.html)));
            let mut d = String::from("[");
            for (i, g) in self.parsed.diags.iter().enumerate() {
                if i > 0 {
                    d.push(',');
                }
                d.push_str(&format!(
                    "{{\"level\":{},\"start\":{},\"end\":{},\"text\":{},\"hint\":{}}}",
                    jstr(if g.level == functor_units::Level::Error {
                        "error"
                    } else {
                        "warning"
                    }),
                    g.span.start,
                    g.span.end,
                    jstr(&g.text),
                    g.hint.as_deref().map(jstr).unwrap_or("null".into())
                ));
            }
            d.push(']');
            o.push_str(&format!(",\"diags\":{d}"));
        }
        if flags & VIEW_SOURCE != 0 {
            o.push_str(&format!(
                ",\"text\":{},\"canonical\":{}",
                jstr(&self.text),
                jstr(&self.canonical())
            ));
        }
        if flags & VIEW_TREE != 0 {
            o.push_str(&format!(",\"outline\":{}", jstr(&self.outline())));
        }
        o.push('}');
        o
    }
}
