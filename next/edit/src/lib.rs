mod layout;

pub use layout::{glyph, layout, value_arg, Before, Cont, Kind, Layout, Stop, ANCHORS, LIMITS, ROLES};

use functor_templates::{Bind, Defs};
use functor_units::{
    outline, parse, print, to_json, Base, Body, Diag, Names, Parsed, Row, Span, Unit,
};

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
    anchor: Option<Caret>,
    undo: Vec<Snap>,
    redo: Vec<Snap>,
    parsed: Parsed,
    stops: Vec<Stop>,
    defs: Defs,
    defs_text: String,
    use_std: bool,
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

fn find_unit(row: &Row, span: Span) -> Option<&Unit> {
    for u in &row.units {
        if u.span == span {
            return Some(u);
        }
        if u.span.start <= span.start && span.end <= u.span.end {
            let mut rows: Vec<&Row> = Vec::new();
            if let Base::Bracket { body, .. } = &u.base {
                push_rows(body, &mut rows);
            }
            if let Some(b) = &u.sub {
                push_rows(b, &mut rows);
            }
            if let Some(b) = &u.sup {
                push_rows(b, &mut rows);
            }
            for a in u.chain.iter().filter_map(|o| o.args.as_ref()) {
                rows.extend(a.iter());
            }
            for r in rows {
                if let Some(x) = find_unit(r, span) {
                    return Some(x);
                }
            }
        }
    }
    None
}

fn is_call_at(units: &[Unit], i: usize) -> bool {
    matches!(units[i].base, Base::Name(_) | Base::Letter(_))
        && units[i].chain.is_empty()
        && units.get(i + 1).is_some_and(|b| {
            b.glued
                && matches!(
                    b.base,
                    Base::Bracket {
                        open: '(',
                        body: Body::Row(_),
                        ..
                    }
                )
        })
}

fn find_row(row: &Row, span: Span) -> Option<&Row> {
    if row.span == span {
        return Some(row);
    }
    for u in &row.units {
        if u.span.start > span.end || u.span.end < span.start {
            continue;
        }
        let mut rows: Vec<&Row> = Vec::new();
        if let Base::Bracket { body, .. } = &u.base {
            push_rows(body, &mut rows);
        }
        if let Some(b) = &u.sub {
            push_rows(b, &mut rows);
        }
        if let Some(b) = &u.sup {
            push_rows(b, &mut rows);
        }
        for a in u.chain.iter().filter_map(|o| o.args.as_ref()) {
            rows.extend(a.iter());
        }
        for r in rows {
            if let Some(x) = find_row(r, span) {
                return Some(x);
            }
        }
    }
    None
}

fn push_rows<'a>(b: &'a Body, rows: &mut Vec<&'a Row>) {
    match b {
        Body::Row(r) => rows.push(r),
        Body::Grid(g) => rows.extend(g.iter().flatten()),
    }
}

impl Default for Editor {
    fn default() -> Self {
        Self::new("")
    }
}

impl Editor {
    pub fn new(text: &str) -> Self {
        let mut names = Names::basic();
        for n in functor_glyphs::names() {
            names.add(n);
        }
        for n in Defs::member_names(functor_templates::STD) {
            names.add(&n);
        }
        let defs = Defs::with_std("", &names);
        let parsed = parse(text, &names);
        let mut e = Editor {
            names,
            text: text.to_string(),
            caret: Caret {
                offset: text.len(),
                depth: 0,
            },
            run: None,
            anchor: None,
            undo: Vec::new(),
            redo: Vec::new(),
            parsed,
            stops: Vec::new(),
            defs,
            defs_text: String::new(),
            use_std: true,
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
        print(&self.defs.canonical(&self.parsed.row))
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
        self.defs = self.make_defs();
        self.refresh();
        self.settle();
    }

    pub fn set_defs(&mut self, text: &str) {
        self.defs_text = text.to_string();
        for n in Defs::member_names(text) {
            self.names.add(&n);
        }
        self.defs = self.make_defs();
        self.refresh();
        self.settle();
    }

    pub fn set_std(&mut self, on: bool) {
        self.use_std = on;
        self.defs = self.make_defs();
        self.refresh();
        self.settle();
    }

    fn make_defs(&self) -> Defs {
        if self.use_std {
            Defs::with_std(&self.defs_text, &self.names)
        } else {
            Defs::parse(&self.defs_text, &self.names)
        }
    }

    pub fn def_diags(&self) -> String {
        let items: Vec<String> = self
            .defs
            .diags
            .iter()
            .map(|d| format!("{{\"line\":{},\"text\":{}}}", d.line, jstr(&d.message)))
            .collect();
        format!("[{}]", items.join(","))
    }

    fn refresh(&mut self) {
        self.parsed = parse(&self.text, &self.names);
        for (span, level, text) in self.defs.lint(&self.parsed.row) {
            self.parsed.diags.push(Diag {
                span,
                level,
                text,
                hint: None,
            });
        }
        self.stops = layout(
            &self.text,
            &self.defs,
            &self.parsed.row,
            &self.parsed.diags,
            false,
            None,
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
            self.anchor = None;
            self.tidy();
        }
    }

    pub fn seek(&mut self, offset: usize) {
        self.anchor = None;
        self.run = None;
        self.caret = self.nearest(offset.min(self.text.len()), usize::MAX / 2);
        let best = self
            .stops
            .iter()
            .filter(|s| s.offset.abs_diff(offset) == self.caret.offset.abs_diff(offset))
            .max_by_key(|s| s.depth)
            .copied();
        if let Some(s) = best {
            self.caret = Caret {
                offset: s.offset,
                depth: s.depth,
            };
        }
    }

    pub fn set_value(&mut self, op_start: usize, arg: usize, value: &str) {
        let mut found: Option<functor_units::Span> = None;
        fn walk(
            r: &functor_units::Row,
            at: usize,
            arg: usize,
            out: &mut Option<functor_units::Span>,
        ) {
            for u in &r.units {
                walk_unit(u, at, arg, out);
            }
        }
        fn walk_body(
            b: &functor_units::Body,
            at: usize,
            arg: usize,
            out: &mut Option<functor_units::Span>,
        ) {
            match b {
                functor_units::Body::Row(r) => walk(r, at, arg, out),
                functor_units::Body::Grid(g) => {
                    g.iter().flatten().for_each(|r| walk(r, at, arg, out))
                }
            }
        }
        fn walk_unit(
            u: &functor_units::Unit,
            at: usize,
            arg: usize,
            out: &mut Option<functor_units::Span>,
        ) {
            if let functor_units::Base::Bracket { body, .. } = &u.base {
                walk_body(body, at, arg, out);
            }
            for op in &u.chain {
                if let Some(args) = &op.args {
                    if op.span.start == at {
                        if let Some(r) = args.get(arg) {
                            let start = r
                                .units
                                .first()
                                .map(|x| x.span.start)
                                .unwrap_or(r.span.start);
                            let end = r.units.last().map(|x| x.span.end).unwrap_or(r.span.start);
                            *out = Some(functor_units::Span { start, end });
                        }
                    }
                    args.iter().for_each(|r| walk(r, at, arg, out));
                }
            }
            for b in [&u.sub, &u.sup].into_iter().flatten() {
                walk_body(b, at, arg, out);
            }
        }
        walk(&self.parsed.row, op_start, arg, &mut found);
        let Some(span) = found else { return };
        let caret = self.caret;
        self.snap();
        if value.is_empty() {
            let head = self.text[..span.start].trim_end_matches(' ');
            if head.ends_with(',') {
                self.splice(head.len() - 1, span.end, "");
            }
        } else {
            self.splice(span.start, span.end, value);
        }
        let shift = value.len() as isize - (span.end - span.start) as isize;
        let off = if caret.offset >= span.end {
            (caret.offset as isize + shift).max(0) as usize
        } else {
            caret.offset
        };
        self.anchor = None;
        self.run = None;
        self.go(off, caret.depth);
    }

    pub fn drag(&mut self, k: usize) {
        if let Some(s) = self.stops.get(k).copied() {
            if self.anchor.is_none() {
                self.anchor = Some(self.caret);
            }
            self.caret = Caret {
                offset: s.offset,
                depth: s.depth,
            };
            self.run = None;
        }
    }

    pub fn key(&mut self, key: &str) {
        if let Some(mv) = key.strip_prefix("Shift") {
            if self.anchor.is_none() {
                self.anchor = Some(self.caret);
            }
            self.motion(mv);
            return;
        }
        if self.motion_key(key) {
            self.anchor = None;
            self.motion(key);
            self.tidy();
            return;
        }
        match key {
            "SelectAll" => self.select_all(),
            "Backspace" => {
                if !self.cut_selection() {
                    self.backspace();
                }
            }
            "Delete" => {
                if !self.cut_selection() {
                    self.delete();
                }
            }
            "Undo" => {
                self.anchor = None;
                self.undo()
            }
            "Redo" => {
                self.anchor = None;
                self.redo()
            }
            _ => {
                let mut cs = key.chars();
                if let (Some(c), None) = (cs.next(), cs.next()) {
                    if self.selection().is_some() {
                        self.snap();
                        self.drop_selection();
                        self.insert(c);
                        self.run = None;
                    } else {
                        self.type_char(c);
                    }
                }
                self.anchor = None;
            }
        }
    }

    fn motion_key(&self, key: &str) -> bool {
        matches!(
            key,
            "AltArrowLeft"
                | "AltArrowRight"
                | "CtrlArrowLeft"
                | "CtrlArrowRight"
                | "ArrowLeft"
                | "ArrowRight"
                | "Home"
                | "End"
        )
    }

    fn motion(&mut self, key: &str) {
        match key {
            "AltArrowLeft" => self.hop(false),
            "AltArrowRight" => self.hop(true),
            "CtrlArrowLeft" => self.jump(false),
            "CtrlArrowRight" => self.jump(true),
            "ArrowLeft" => self.step(-1),
            "ArrowRight" => self.step(1),
            "Home" => self.edge(false),
            "End" => self.edge(true),
            _ => {}
        }
    }

    fn same_row(a: &Stop, b: &Stop) -> bool {
        a.depth == b.depth && a.row == b.row && a.cont == b.cont
    }

    fn find(&self, c: Caret) -> Option<usize> {
        self.stops
            .iter()
            .position(|s| s.offset == c.offset && s.depth == c.depth)
    }

    fn lift(&self, k: usize, after: bool) -> Option<usize> {
        let s = self.stops[k];
        if s.depth == 0 {
            return None;
        }
        let q = self.stops.iter().position(|q| {
            q.depth + 1 == s.depth
                && matches!(q.before, Some(b) if b.span.start < s.offset && s.offset <= b.span.end)
        })?;
        if after {
            return Some(q);
        }
        let ustart = self.stops[q].before.unwrap().span.start;
        let qs = self.stops[q];
        self.stops
            .iter()
            .position(|t| Self::same_row(t, &qs) && t.next == Some(ustart))
    }

    pub fn selection(&self) -> Option<(Stop, Stop)> {
        let a = self.find(self.anchor?)?;
        let f = self.find(self.caret)?;
        let (mut l, mut r) = if a <= f { (a, f) } else { (f, a) };
        while !Self::same_row(&self.stops[l], &self.stops[r]) {
            let (dl, dr) = (self.stops[l].depth, self.stops[r].depth);
            if dl >= dr {
                l = self.lift(l, false)?;
            }
            if dr >= dl {
                r = self.lift(r, true)?;
            }
        }
        let (l, r) = (self.stops[l], self.stops[r]);
        if l.offset == r.offset {
            return None;
        }
        Some((l, r))
    }

    pub fn selected_text(&self) -> String {
        match self.selection() {
            Some((l, r)) => self.text[l.offset..r.offset].trim().to_string(),
            None => String::new(),
        }
    }

    fn drop_selection(&mut self) {
        if let Some((l, r)) = self.selection() {
            self.anchor = None;
            if matches!(l.cont, Cont::Text { .. }) {
                self.splice(l.offset, r.offset, "");
                self.go(l.offset, l.depth);
            } else {
                self.remove(l.offset, r.offset, l.depth);
            }
        }
    }

    fn cut_selection(&mut self) -> bool {
        if self.selection().is_none() {
            self.anchor = None;
            return false;
        }
        self.snap();
        self.drop_selection();
        self.run = None;
        true
    }

    pub fn cut(&mut self) -> String {
        let t = self.selected_text();
        self.cut_selection();
        t
    }

    pub fn paste(&mut self, text: &str) {
        let text: String = text
            .chars()
            .filter(|c| *c != '\n' && *c != '\r' && *c != '\t')
            .collect();
        if text.is_empty() {
            return;
        }
        self.snap();
        self.drop_selection();
        let s = self.stop();
        let depth = s.depth;
        let at = if matches!(s.cont, Cont::Text { .. }) {
            s.offset
        } else {
            self.ins_point(&s)
        };
        let body: String = if matches!(s.cont, Cont::Text { .. }) {
            text.chars().filter(|c| *c != '"').collect()
        } else {
            text.clone()
        };
        let mut ins = String::new();
        let first = body.chars().next().unwrap_or(' ');
        let last = body.chars().next_back().unwrap_or(' ');
        let textual = matches!(s.cont, Cont::Text { .. });
        let joins = body.chars().all(|c| c.is_ascii_digit())
            && s.before
                .map(|b| b.number && b.span.end == at)
                .unwrap_or(false);
        if !textual && !joins && self.prev_char(at).map(word).unwrap_or(false) && word(first) {
            ins.push(' ');
        }
        ins.push_str(&body);
        if !textual
            && self
                .next_char(at)
                .map(|n| word(n) || n == '"')
                .unwrap_or(false)
            && word(last)
        {
            ins.push(' ');
        }
        if let Cont::Slot { grouped: false, .. } = s.cont {
            ins = format!("({ins})");
            if s.row.end > s.row.start {
                let inner = self.text[s.row.start..s.row.end].to_string();
                let before = &inner[..at - s.row.start];
                let after = &inner[at - s.row.start..];
                let joined = format!("({before}{}{after})", &ins[1..ins.len() - 1]);
                let land = s.row.start + 1 + before.len() + ins.len() - 2;
                self.splice(s.row.start, s.row.end, &joined);
                self.go(land, depth);
                self.run = None;
                return;
            }
        }
        let land = at + ins.len();
        self.splice(at, at, &ins);
        self.go(land, depth);
        self.run = None;
    }

    fn select_all(&mut self) {
        let cur = match self.selection() {
            Some((l, r)) => {
                let li = self
                    .find(Caret {
                        offset: l.offset,
                        depth: l.depth,
                    })
                    .unwrap_or(0);
                let ri = self
                    .find(Caret {
                        offset: r.offset,
                        depth: r.depth,
                    })
                    .unwrap_or(0);
                let first = self
                    .stops
                    .iter()
                    .position(|t| Self::same_row(t, &l))
                    .unwrap_or(0);
                let last = self
                    .stops
                    .iter()
                    .rposition(|t| Self::same_row(t, &l))
                    .unwrap_or(0);
                if li == first && ri == last {
                    match (self.lift(li, false), self.lift(ri, true)) {
                        (Some(a), Some(b)) => Some((a, b)),
                        _ => None,
                    }
                } else {
                    Some((first, last))
                }
            }
            None => {
                let c = self.stop();
                let first = self
                    .stops
                    .iter()
                    .position(|t| Self::same_row(t, &c))
                    .unwrap_or(0);
                let last = self
                    .stops
                    .iter()
                    .rposition(|t| Self::same_row(t, &c))
                    .unwrap_or(0);
                if self.stops[first].offset == self.stops[last].offset {
                    let i = self.index();
                    match (self.lift(i, false), self.lift(i, true)) {
                        (Some(a), Some(b)) => Some((a, b)),
                        _ => None,
                    }
                } else {
                    Some((first, last))
                }
            }
        };
        if let Some((a, b)) = cur {
            let (sa, sb) = (self.stops[a], self.stops[b]);
            self.anchor = Some(Caret {
                offset: sa.offset,
                depth: sa.depth,
            });
            self.caret = Caret {
                offset: sb.offset,
                depth: sb.depth,
            };
        }
        self.run = None;
    }

    fn delete(&mut self) {
        let s = self.stop();
        if s.before.is_none() && s.next.is_none() {
            self.backspace();
            return;
        }
        let Some(n) = s.next else {
            self.select_owner();
            return;
        };
        let end = self
            .stops
            .iter()
            .find(|t| t.depth == s.depth && t.before.is_some_and(|b| b.span.start == n))
            .copied();
        let atom = find_row(&self.parsed.row, s.row)
            .and_then(|r| r.units.iter().find(|u| u.span.start == n))
            .and_then(|u| self.atom(s.row, u.span));
        if let Some(a) = atom {
            self.snap();
            self.remove(a.start, a.end, s.depth);
            self.run = None;
            return;
        }
        let Some(b) = end.and_then(|t| t.before) else {
            return;
        };
        if b.kind == Kind::Leaf {
            if let Some([l, r]) = self.unwrap_cut(s.row, b.span) {
                self.snap();
                self.splice(r.0, r.1, "");
                self.splice(l.0, l.1, "");
                self.go(l.0, s.depth);
                self.run = None;
                return;
            }
        }
        let whole = find_row(&self.parsed.row, s.row).and_then(|r| {
            let i = r.units.iter().position(|u| u.span == b.span)?;
            let u = &r.units[i];
            let call = is_call_at(&r.units, i);
            (call || !u.chain.is_empty() || u.has_slots()).then(|| Span {
                start: u.span.start,
                end: if call {
                    r.units[i + 1].span.end
                } else {
                    u.span.end
                },
            })
        });
        if let Some(w) = whole {
            if self.unwrap_cut(s.row, b.span).is_none() {
                self.select_unit(w, s.depth);
                if let Some(a) = self.anchor.as_mut() {
                    std::mem::swap(&mut self.caret, a);
                }
                return;
            }
        }
        if b.kind == Kind::Leaf {
            self.snap();
            if self.erase_leaf(s.row, b.span, s.depth) {
                self.run = None;
                return;
            }
            self.undo.pop();
        }
        if b.kind != Kind::Open {
            self.snap();
            self.remove(b.span.start, b.span.end, s.depth);
            self.run = None;
            return;
        }
        match self.unwrap_cut(s.row, b.span) {
            Some([l, r]) if l.0 == b.span.start => {
                self.snap();
                self.splice(r.0, r.1, "");
                self.splice(l.0, l.1, "");
                self.go(l.0, s.depth);
                self.run = None;
            }
            _ => {
                self.select_unit(b.span, s.depth);
                if let Some(a) = self.anchor.as_mut() {
                    std::mem::swap(&mut self.caret, a);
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
                t.starts_with("nil") && !t[3..].starts_with(|c: char| c.is_ascii_alphanumeric())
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
        let first = self.stops.iter().position(|t| Self::same_row(t, &cur));
        let last = self.stops.iter().rposition(|t| Self::same_row(t, &cur));
        let i = self.index();
        if (end && last == Some(i)) || (!end && first == Some(i)) {
            if let Some(k) = self.lift(i, end) {
                let p = self.stops[k];
                let pick = if end {
                    self.stops.iter().rposition(|t| Self::same_row(t, &p))
                } else {
                    self.stops.iter().position(|t| Self::same_row(t, &p))
                };
                let t = self.stops[pick.unwrap_or(k)];
                self.caret = Caret {
                    offset: t.offset,
                    depth: t.depth,
                };
                self.run = None;
                return;
            }
        }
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

    fn tidy(&mut self) {
        let mut snapped = false;
        for _ in 0..64 {
            let c = self.caret.offset;
            let Some((_, sp)) = self
                .defs
                .redundant_brackets(&self.parsed.row)
                .into_iter()
                .find(|(g, _)| c <= g.start || c >= g.end)
            else {
                break;
            };
            if !snapped {
                self.snap();
                snapped = true;
            }
            self.text.replace_range(sp.end - 1..sp.end, "");
            self.text.replace_range(sp.start..sp.start + 1, "");
            let off = if c >= sp.end { c - 2 } else { c };
            self.run = None;
            self.refresh();
            self.go(off, self.caret.depth);
        }
    }

    fn type_char(&mut self, c: char) {
        let before = self.text.clone();
        let merge = word(c) && self.run == Some(self.caret.offset) && !self.undo.is_empty();
        if !merge {
            self.snap();
        } else {
            self.redo.clear();
        }
        let keep_run = self.insert(c);
        if !keep_run {
            self.run = None;
        }
        if self.text == before && !merge {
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
        if (word(c) || c.is_ascii_digit())
            && s.next == Some(at)
            && self.text[at..].starts_with("()")
        {
            self.go(at + 1, depth + 1);
            return self.insert(c);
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
        let bare = s
            .before
            .filter(|b| b.span.end == at && n != Some('('))
            .and_then(|b| find_unit(&self.parsed.row, b.span))
            .is_some_and(|u| {
                self.defs.takes_next(u)
                    && matches!(u.base, Base::Name(_))
                    && u.chain.is_empty()
                    && !u.has_slots()
            });
        if bare {
            let opens = c.is_ascii_digit();
            if opens {
                self.splice(at, at, "()");
                self.go(at + 1, depth + 1);
                self.run = None;
                return self.insert(c);
            }
        }
        if c == ' ' {
            let func = s
                .before
                .filter(|b| b.span.end == at)
                .and_then(|b| find_unit(&self.parsed.row, b.span))
                .is_some_and(|u| self.defs.takes_next(u));
            if func && n != Some('(') {
                self.splice(at, at, "()");
                self.go(at + 1, depth + 1);
                return false;
            }
            self.splice(at, at, " ");
            self.go(at + 1, depth);
            return false;
        }
        if c == '/' {
            let mut start = at;
            let mut count = 0;
            if let Some(row) = find_row(&self.parsed.row, s.row) {
                let end = row.units.iter().take_while(|u| u.span.end <= at).count();
                let (first, items) = self.defs.run_start(&row.units, end);
                count = items;
                if end > first {
                    start = row.units[first].span.start;
                }
            }
            let mut at = at;
            if count == 0 {
                self.splice(at, at, "()/()");
                self.go(at + 1, depth + 1);
                return false;
            }
            if count >= 2 {
                self.splice(at, at, ")");
                self.splice(start, start, "(");
                at += 2;
            }
            self.splice(at, at, "/()");
            self.go(at + 2, depth + 1);
            return false;
        }
        let digit_joins = c.is_ascii_digit()
            && s.before
                .map(|b| b.number && b.span.end == at)
                .unwrap_or(false);
        if word(c) && s.next == Some(at) {
            let t = &self.text[at..];
            if t.starts_with("nil") && !t[3..].starts_with(|x: char| x.is_ascii_alphanumeric()) {
                let pre = if p.map(word).unwrap_or(false) {
                    " "
                } else {
                    ""
                };
                let ins = format!("{pre}{c}");
                self.splice(at, at + 3, &ins);
                self.go(at + ins.len(), depth);
                self.run = Some(self.caret.offset);
                return true;
            }
        }
        if word(c) {
            if let Some(p) = p {
                if word(p) && !open_run && !digit_joins {
                    pre.push(' ');
                }
            }
            if let Some(n) = n {
                if word(n) || n == '"' {
                    post.push(' ');
                }
            }
        }
        if let Some(n) = n {
            if s.next == Some(at)
                && !word(c)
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
        if word(c) || c == '.' {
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
                self.select_unit(unit, depth - 1);
            }
            return false;
        }
        if let Cont::Arg {
            op, whole: true, ..
        } = s.cont
        {
            if s.before.is_none() && s.next.is_none() {
                self.splice(op.start, op.end, "");
                self.go(op.start, depth - 1);
                return false;
            }
        }
        let ins = self.ins_point(&s);
        if ins > at {
            self.splice(ins - 1, ins, "");
            self.go(at, depth);
            return false;
        }
        if let (
            Cont::Bracket { empty: false, .. }
            | Cont::Arg {
                only_empty: false, ..
            },
            None,
            None,
        ) = (s.cont, s.before, s.next)
        {
            let head = self.text[..at].trim_end_matches(' ');
            if head.ends_with(',') || head.ends_with(';') {
                let sep = head.len() - 1;
                let mut end = at;
                while self.text.as_bytes().get(end) == Some(&b' ') {
                    end += 1;
                }
                self.splice(sep, end, "");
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
                        ..
                    } => {
                        let open = self.text[op.start..op.end]
                            .find('(')
                            .map(|i| op.start + i)
                            .unwrap_or(op.end);
                        self.splice(open, op.end, "");
                        self.go(open, depth - 1);
                    }
                    Cont::Top => {}
                    _ => self.select_owner(),
                }
                false
            }
            Some(b) => match b.kind {
                Kind::Open => {
                    if let Some([l, r]) = self.unwrap_cut(s.row, b.span) {
                        self.splice(r.0, r.1, "");
                        self.splice(l.0, l.1, "");
                        self.go(r.0 - (l.1 - l.0), depth);
                    } else {
                        let start = find_row(&self.parsed.row, s.row)
                            .and_then(|r| {
                                let i = r.units.iter().position(|u| u.span == b.span)?;
                                (i > 0 && is_call_at(&r.units, i - 1))
                                    .then(|| r.units[i - 1].span.start)
                            })
                            .unwrap_or(b.span.start);
                        self.select_unit(
                            Span {
                                start,
                                end: b.span.end,
                            },
                            depth,
                        );
                    }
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
                    if let Some([l, r]) = self.unwrap_cut(s.row, b.span) {
                        self.splice(r.0, r.1, "");
                        self.splice(l.0, l.1, "");
                        self.go(r.0 - (l.1 - l.0), depth);
                        return false;
                    }
                    if self.erase_leaf(s.row, b.span, depth) {
                        return false;
                    }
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

    fn atom(&self, row: Span, span: Span) -> Option<Span> {
        let row = find_row(&self.parsed.row, row)?;
        let i = row.units.iter().position(|u| u.span == span)?;
        let m =
            self.defs.match_row(&row.units).into_iter().find(|m| {
                m.binds.is_empty() && (m.start..m.end).contains(&i) && m.end - m.start > 1
            })?;
        Some(Span {
            start: row.units[m.start].span.start,
            end: row.units[m.end - 1].span.end,
        })
    }

    fn sole_hole(&self, row: Span, span: Span) -> bool {
        let Some(row) = find_row(&self.parsed.row, row) else {
            return false;
        };
        let Some(i) = row.units.iter().position(|u| u.span == span) else {
            return false;
        };
        self.defs.match_row(&row.units).iter().any(|m| {
            m.binds
                .iter()
                .any(|(_, b)| matches!(b, Bind::Unit(k, _) if *k == i))
        })
    }

    fn erase_leaf(&mut self, row: Span, span: Span, depth: usize) -> bool {
        if let Some(a) = self.atom(row, span) {
            self.remove(a.start, a.end, depth);
            return true;
        }
        if self.sole_hole(row, span) {
            self.splice(span.start, span.end, "()");
            self.go(span.start + 1, depth + 1);
            return true;
        }
        false
    }

    fn unwrap_cut(&self, row: Span, span: Span) -> Option<[(usize, usize); 2]> {
        let row = find_row(&self.parsed.row, row)?;
        let i = row.units.iter().position(|u| u.span == span)?;
        let u = &row.units[i];
        let call =
            i > 0 && u.glued && matches!(row.units[i - 1].base, Base::Name(_) | Base::Letter(_));
        for m in self.defs.match_row(&row.units) {
            if m.end != i + 1 && !(m.start..m.end).contains(&i) {
                continue;
            }
            if m.binds
                .iter()
                .any(|(_, b)| matches!(b, Bind::Unit(k, true) if *k == i))
            {
                return None;
            }
            if (m.end == i + 1 || m.start == i) && m.binds.len() == 1 {
                let (a, e) = match m.binds[0].1 {
                    Bind::Unit(k, _) => (k, k + 1),
                    Bind::Run(a, e) => (a, e),
                    _ => return None,
                };
                if a > m.start && e < m.end {
                    let left = (row.units[m.start].span.start, row.units[a].span.start);
                    let right = (row.units[e - 1].span.end, row.units[m.end - 1].span.end);
                    return Some([left, right]);
                }
            }
        }
        match &u.base {
            Base::Bracket {
                open: '(' | '[' | '{',
                body: Body::Row(inner),
                ..
            } if !call && u.chain.is_empty() && !u.has_slots() && !inner.units.is_empty() => {
                let first = inner.units.first()?.span.start;
                let last = inner.units.last()?.span.end;
                Some([(u.span.start, first), (last, u.span.end)])
            }
            _ => None,
        }
    }

    fn select_unit(&mut self, span: Span, depth: usize) {
        let from = self
            .stops
            .iter()
            .find(|t| t.depth == depth && t.next == Some(span.start));
        let to = self
            .stops
            .iter()
            .find(|t| t.depth == depth && t.offset == span.end);
        if let (Some(from), Some(to)) = (from.copied(), to.copied()) {
            self.anchor = Some(Caret {
                offset: to.offset,
                depth: to.depth,
            });
            self.caret = Caret {
                offset: from.offset,
                depth: from.depth,
            };
        }
    }

    fn select_owner(&mut self) {
        let Some(k) = self.find(self.caret) else {
            return;
        };
        if let (Some(a), Some(b)) = (self.lift(k, true), self.lift(k, false)) {
            let (a, b) = (self.stops[a], self.stops[b]);
            self.anchor = Some(Caret {
                offset: a.offset,
                depth: a.depth,
            });
            self.caret = Caret {
                offset: b.offset,
                depth: b.depth,
            };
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
        let mut end = end;
        let opener = self
            .prev_char(start)
            .map(|c| matches!(c, '(' | '[' | '{' | ',' | ';'))
            .unwrap_or(true);
        if opener {
            while self.next_char(end) == Some(' ') {
                end += 1;
            }
        }
        let after = self.next_char(end);
        let p = self.prev_char(start);
        let joint = match (p, after) {
            (Some(p), Some(n)) => {
                word(p) && word(n)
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
        o.push_str(&format!(",\"defdiags\":{}", self.def_diags()));
        if flags & VIEW_BOXES != 0 {
            let sel = self.selection();
            let l = layout(
                &self.text,
                &self.defs,
                &self.parsed.row,
                &self.parsed.diags,
                true,
                if sel.is_some() {
                    None
                } else {
                    Some((self.caret.offset, self.caret.depth))
                },
                sel.map(|(a, b)| (a.offset, b.offset, a.depth)),
            );
            o.push_str(&format!(",\"html\":{}", jstr(&l.html)));
            let mut d = String::from("[");
            for (i, g) in self.parsed.diags.iter().enumerate() {
                if i > 0 {
                    d.push(',');
                }
                d.push_str(&format!(
                    "{{\"level\":{},\"start\":{},\"end\":{},\"text\":{},\"hint\":{}}}",
                    jstr(match g.level {
                        functor_units::Level::Error => "error",
                        functor_units::Level::Warning => "warning",
                        functor_units::Level::Info => "info",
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
