use functor_defs::Defs;
use functor_prim::Span;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Char(char),
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    Undo,
    Unbox,
    SelLeft,
    SelRight,
    SelHome,
    SelEnd,
    SelAll,
}

pub struct Editor {
    pub text: String,
    pub caret: usize,
    pub sel: Option<Span>,
    anchor: usize,
    defs: Defs,
    undo: Vec<(String, usize)>,
}

const SLOT: &str = "(())";

impl Editor {
    pub fn new(defs: Defs) -> Editor {
        Editor::with_text(defs, "")
    }

    pub fn with_text(defs: Defs, text: &str) -> Editor {
        Editor {
            text: text.to_string(),
            caret: text.len(),
            sel: None,
            anchor: 0,
            defs,
            undo: Vec::new(),
        }
    }

    pub fn set_defs(&mut self, defs: Defs) {
        self.defs = defs;
        self.seek(self.caret);
    }

    pub fn set_text(&mut self, text: &str) {
        self.save();
        self.text = text.to_string();
        self.sel = None;
        self.caret = self.text.len();
    }

    pub fn seek(&mut self, at: usize) {
        self.sel = None;
        let stops = self.stops();
        self.caret = stops
            .into_iter()
            .min_by_key(|&k| k.abs_diff(at))
            .unwrap_or(0);
    }

    pub fn html(&self) -> String {
        let t = &self.text;
        let atoms = self.defs.atoms(t);
        let mut out = String::new();
        let mut k = 0;
        let caret = |out: &mut String, at: usize| {
            if self.sel.is_none() && at == self.caret {
                out.push_str("<i class=c></i>");
            }
        };
        while k < t.len() {
            caret(&mut out, k);
            if let Some(s) = self.sel {
                if s.start == k {
                    out.push_str("<span class=sel>");
                }
            }
            if t[k..].starts_with(SLOT) {
                out.push_str(&format!("<b class='box empty' data-k={}>", k + 1));
                caret(&mut out, k + 1);
                caret(&mut out, k + 2);
                caret(&mut out, k + 3);
                out.push_str("</b>");
                k += 4;
            } else if let Some(a) = atoms.iter().find(|a| a.start == k) {
                let w = &t[a.start..a.end];
                let cls = if w.starts_with('.') { "op" } else { "name" };
                out.push_str(&format!(
                    "<span class={cls} data-k={k} data-e={}>{}</span>",
                    a.end,
                    esc(w)
                ));
                k = a.end;
            } else {
                let ch = t[k..].chars().next().unwrap();
                match ch {
                    '(' => out.push_str(&format!("<b class=box data-k={}>", k + 1)),
                    ')' => out.push_str(&format!("<span class=end data-k={k}></span></b>")),
                    ' ' => out.push_str(&format!("<span class=sp data-k={k}> </span>")),
                    _ => out.push_str(&format!(
                        "<span data-k={k} data-e={}>{}</span>",
                        k + ch.len_utf8(),
                        esc(&ch.to_string())
                    )),
                }
                k += ch.len_utf8();
            }
            if let Some(s) = self.sel {
                if s.end == k {
                    out.push_str("</span>");
                }
            }
        }
        caret(&mut out, t.len());
        out
    }

    pub fn defs(&self) -> &Defs {
        &self.defs
    }

    pub fn stops(&self) -> Vec<usize> {
        let atoms = self.defs.atoms(&self.text);
        let mut out: Vec<usize> = self
            .text
            .char_indices()
            .map(|(k, _)| k)
            .chain(std::iter::once(self.text.len()))
            .filter(|&k| !atoms.iter().any(|a| a.start < k && k < a.end))
            .collect();
        out.dedup();
        out
    }

    pub fn objects(&self) -> Vec<Span> {
        self.defs.objects(&self.text)
    }

    pub fn type_str(&mut self, s: &str) {
        for c in s.chars() {
            self.key(Key::Char(c));
        }
    }

    pub fn key(&mut self, k: Key) {
        self.press(k);
        if self.sel.is_none() {
            let c = self.caret;
            if let Some(a) = self
                .defs
                .atoms(&self.text)
                .into_iter()
                .find(|a| a.start < c && c < a.end)
            {
                self.caret = a.end;
            }
        }
    }

    fn press(&mut self, k: Key) {
        match k {
            Key::Char(')') if self.sel.is_none() && self.close_ahead().is_some() => {
                self.caret = self.close_ahead().unwrap();
            }
            Key::Char(c) => {
                self.save();
                self.insert(c);
            }
            Key::Backspace => self.erase(false),
            Key::Delete => self.erase(true),
            Key::Left => self.step(false),
            Key::Right => self.step(true),
            Key::Home => {
                self.sel = None;
                self.caret = 0;
            }
            Key::End => {
                self.sel = None;
                self.caret = self.text.len();
            }
            Key::Unbox => self.unbox(),
            Key::SelLeft | Key::SelRight | Key::SelHome | Key::SelEnd | Key::SelAll => self.select(k),
            Key::Undo => {
                self.sel = None;
                if let Some((t, c)) = self.undo.pop() {
                    self.text = t;
                    self.caret = c;
                }
            }
        }
    }

    fn select(&mut self, k: Key) {
        if self.sel.is_none() {
            self.anchor = self.caret;
        }
        let stops = self.stops();
        let head = match k {
            Key::SelLeft => stops.iter().rev().copied().find(|&s| s < self.caret).unwrap_or(self.caret),
            Key::SelRight => stops.iter().copied().find(|&s| s > self.caret).unwrap_or(self.caret),
            Key::SelHome => 0,
            Key::SelEnd => self.text.len(),
            _ => {
                self.anchor = 0;
                self.text.len()
            }
        };
        self.caret = head;
        let (mut a, mut b) = (self.anchor.min(head), self.anchor.max(head));
        if a == b {
            self.sel = None;
            return;
        }
        let mut spans = self.defs.objects(&self.text);
        spans.extend(self.defs.atoms(&self.text));
        let wholes = self.defs.wholes(&self.text);
        loop {
            let cross = spans
                .iter()
                .copied()
                .find(|o| (o.start < a && a < o.end && b > o.end) || (o.start < b && b < o.end && a < o.start));
            let split = wholes
                .iter()
                .find(|(o, parts)| {
                    o.start <= a && b <= o.end && (o.start, o.end) != (a, b)
                        && !parts.iter().any(|p| p.start <= a && b <= p.end)
                })
                .map(|(o, _)| *o);
            match cross.or(split) {
                Some(o) => {
                    a = a.min(o.start);
                    b = b.max(o.end);
                }
                None => break,
            }
        }
        self.caret = if head >= self.anchor { b } else { a };
        self.sel = Some(Span::new(a, b));
    }

    fn close_ahead(&self) -> Option<usize> {
        if let Some(s) = self.slot_at(self.caret) {
            return Some(s + 4);
        }
        self.text[self.caret..]
            .starts_with(')')
            .then_some(self.caret + 1)
    }

    fn save(&mut self) {
        self.undo.push((self.text.clone(), self.caret));
    }

    fn step(&mut self, right: bool) {
        if let Some(s) = self.sel.take() {
            self.caret = if right { s.end } else { s.start };
            return;
        }
        let stops = self.stops();
        let next = if right {
            stops.into_iter().find(|&k| k > self.caret)
        } else {
            stops.into_iter().rev().find(|&k| k < self.caret)
        };
        if let Some(k) = next {
            self.caret = k;
        }
    }

    fn splice(&mut self, a: usize, b: usize, with: &str) {
        self.text.replace_range(a..b, with);
    }

    fn slot_at(&self, at: usize) -> Option<usize> {
        let t = &self.text;
        (at.saturating_sub(3)..at).find(|&s| t.get(s..s + 4) == Some(SLOT) && s < at && at < s + 4)
    }

    fn insert(&mut self, c: char) {
        if let Some(s) = self.sel.take() {
            self.remove(s.start, s.end);
        }
        if let Some(s) = self.slot_at(self.caret) {
            self.splice(s, s + 4, "()");
            self.caret = s + 1;
        }
        if c != '.' && self.text[..self.caret].ends_with(')') {
            let rest = &self.text[self.caret..];
            if rest.starts_with(".p") && !rest[2..].starts_with(|c: char| c.is_alphanumeric()) {
                self.caret += 2;
            }
        }
        let at = self.caret;
        if c == '(' {
            let u = self.unit_before(at);
            let body = self.text[u..at].to_string();
            if !body.is_empty() && self.takes_input(&body) {
                self.splice(at, at, SLOT);
                self.caret = at + 1;
                return;
            }
            self.splice(at, at, "(()).p");
            self.caret = at + 1;
            return;
        }
        if c == ' ' {
            let u = self.unit_before(at);
            let body = self.text[u..at].to_string();
            if !body.is_empty() && self.defs.errors(&body).is_empty() {
                let canon = self.defs.canonical(&body);
                self.splice(u, at, &canon);
                let at = u + canon.len();
                if self.takes_input(&canon) {
                    self.splice(at, at, SLOT);
                    self.caret = at + 1;
                    return;
                }
                self.splice(at, at, " ");
                self.caret = at + 1;
                return;
            }
        }
        self.splice(at, at, &c.to_string());
        self.caret = at + c.len_utf8();
    }

    fn unbox(&mut self) {
        self.sel = None;
        let mut at = self.caret;
        while at > 0 && self.text[..at].ends_with(' ') {
            at -= 1;
        }
        let u = self.unit_before(at);
        let body = self.text[u..at].to_string();
        if body.is_empty() {
            return;
        }
        let pure = self.defs.pure(&body);
        if pure == body {
            return;
        }
        self.save();
        let end = self.caret;
        self.splice(u, end, &pure);
        self.caret = u + pure.len();
    }

    fn takes_input(&self, body: &str) -> bool {
        let d = &self.defs;
        let with = format!("{body}{SLOT}");
        d.errors(&with).is_empty() && d.read(&with).row.len() <= d.read(body).row.len()
    }

    fn unit_before(&self, at: usize) -> usize {
        let t = &self.text[..at];
        let mut depth = 0i32;
        let mut start = at;
        for (k, ch) in t.char_indices().rev() {
            match ch {
                ')' => depth += 1,
                '(' => {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                }
                _ if depth == 0
                    && (ch.is_whitespace()
                        || ch == ','
                        || ch == ';'
                        || (!ch.is_alphanumeric()
                            && !"._?\"".contains(ch)
                            && self.defs.anchor_def(ch).is_none())) =>
                {
                    break
                }
                _ => {}
            }
            start = k;
        }
        start
    }

    fn erase(&mut self, forward: bool) {
        if let Some(s) = self.sel.take() {
            self.save();
            self.remove(s.start, s.end);
            return;
        }
        let at = self.caret;
        let t = &self.text;
        if (forward && at >= t.len()) || (!forward && at == 0) {
            return;
        }
        if let Some(s) = self.slot_at(at) {
            self.sel = self.enclosing(s).or(Some(Span::new(s, s + 4)));
            return;
        }
        let atoms = self.defs.atoms(t);
        let atom = atoms
            .iter()
            .find(|a| if forward { a.start == at } else { a.end == at })
            .copied();
        if let Some(a) = atom {
            self.save();
            self.remove(a.start, a.end);
            return;
        }
        let ch = if forward {
            t[at..].chars().next().unwrap()
        } else {
            t[..at].chars().next_back().unwrap()
        };
        let pair = match (forward, ch) {
            (true, '(') => match_close(t, at).map(|e| Span::new(at, e)),
            (false, ')') => match_open(t, at - 1).map(|s| Span::new(s, at)),
            (true, ')') | (false, '(') => self.enclosing(at),
            _ => None,
        };
        if matches!(ch, '(' | ')') {
            self.sel = pair;
            return;
        }
        self.save();
        let n = ch.len_utf8();
        if forward {
            self.remove(at, at + n);
        } else {
            self.remove(at - n, at);
        }
    }

    fn enclosing(&self, at: usize) -> Option<Span> {
        let t = &self.text;
        let mut depth = 0i32;
        for (k, ch) in t[..at].char_indices().rev() {
            match ch {
                ')' => depth += 1,
                '(' => {
                    if depth == 0 {
                        return match_close(t, k).map(|e| Span::new(k, e));
                    }
                    depth -= 1;
                }
                _ => {}
            }
        }
        None
    }

    fn remove(&mut self, a: usize, b: usize) {
        let was_full =
            a > 0 && self.text[..a].ends_with('(') && self.text[b..].starts_with(')') && b > a;
        self.splice(a, b, "");
        self.caret = a;
        if was_full {
            self.splice(a, a, "()");
            self.caret = a;
        }
    }
}

fn match_close(t: &str, open: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (k, ch) in t[open..].char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(open + k + 1);
                }
            }
            _ => {}
        }
    }
    None
}

fn match_open(t: &str, close: usize) -> Option<usize> {
    let mut depth = 0i32;
    for (k, ch) in t[..=close].char_indices().rev() {
        match ch {
            ')' => depth += 1,
            '(' => {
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

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
