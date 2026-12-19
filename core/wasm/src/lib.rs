#![allow(clippy::missing_safety_doc)]

use functor_core_edit::{Editor, Key};
use functor_defs::{Defs, Level};
use std::cell::RefCell;

thread_local! {
    static ED: RefCell<Option<Editor>> = const { RefCell::new(None) };
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static DISPLAY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn defs(user: &str) -> Defs {
    Defs::std_with(user, Box::new(functor_core_glyph::is_name))
}

fn with<R>(f: impl FnOnce(&mut Editor) -> R) -> R {
    ED.with(|e| {
        let mut e = e.borrow_mut();
        let ed = e.get_or_insert_with(|| Editor::new(defs("")));
        f(ed)
    })
}

#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len.max(1));
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

#[no_mangle]
pub unsafe extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    drop(Vec::from_raw_parts(ptr, 0, len.max(1)));
}

unsafe fn input(ptr: *const u8, len: usize) -> String {
    String::from_utf8_lossy(std::slice::from_raw_parts(ptr, len)).into_owned()
}

#[no_mangle]
pub extern "C" fn set_display(display: u32) {
    DISPLAY.with(|d| d.set(display != 0));
}

#[no_mangle]
pub unsafe extern "C" fn set_text(ptr: *const u8, len: usize) {
    let s = input(ptr, len);
    with(|e| e.set_text(&s));
}

#[no_mangle]
pub unsafe extern "C" fn set_defs(ptr: *const u8, len: usize) {
    let s = input(ptr, len);
    with(|e| e.set_defs(defs(&s)));
}

#[no_mangle]
pub unsafe extern "C" fn key(ptr: *const u8, len: usize) {
    let s = input(ptr, len);
    let k = match s.as_str() {
        "Backspace" => Key::Backspace,
        "Delete" => Key::Delete,
        "ArrowLeft" => Key::Left,
        "ArrowRight" => Key::Right,
        "Home" => Key::Home,
        "End" => Key::End,
        "Undo" => Key::Undo,
        "Unbox" => Key::Unbox,
        "Shift+ArrowLeft" => Key::SelLeft,
        "Shift+ArrowRight" => Key::SelRight,
        "Shift+Home" => Key::SelHome,
        "Shift+End" => Key::SelEnd,
        "SelectAll" => Key::SelAll,
        _ => {
            for c in s.chars() {
                with(|e| e.key(Key::Char(c)));
            }
            return;
        }
    };
    with(|e| e.key(k));
}

#[no_mangle]
pub extern "C" fn seek(at: usize) {
    with(|e| e.seek(at));
}

fn js(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 32 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

#[no_mangle]
pub extern "C" fn state() -> usize {
    let s = with(|e| {
        let d = e.defs();
        let t = &e.text;
        let r = d.read(t);
        let diags: Vec<String> = r
            .diags
            .iter()
            .map(|x| {
                format!(
                    "{{\"error\":{},\"text\":{},\"at\":{}}}",
                    x.level == Level::Error,
                    js(&x.text),
                    js(&t[x.span.start.min(t.len())..x.span.end.min(t.len())])
                )
            })
            .collect();
        let lines: Vec<String> = d
            .diags
            .iter()
            .map(|x| js(&format!("line {}: {}", x.line, x.text)))
            .collect();
        let (svg, draw_errors, marks) = functor_core_layout::svg_marks(&d.expand(&r), DISPLAY.with(|x| x.get()));
        let draw_errors: Vec<String> = draw_errors.iter().map(|x| js(x)).collect();
        format!(
            "{{\"sel\":{},\"marks\":{},\"caret\":{},\"svg\":{},\"draw_errors\":[{}],\"html\":{},\"text\":{},\"canonical\":{},\"pure\":{},\"long\":{},\"pure_long\":{},\"diags\":[{}],\"lines\":[{}],\"objects\":{}}}",
            e.sel.map(|s| format!("[{},{}]", s.start, s.end)).unwrap_or("null".into()),
            marks_js(&marks),
            e.caret,
            js(&svg),
            draw_errors.join(","),
            js(&e.html()),
            js(t),
            js(&d.canonical(t)),
            js(&d.pure(t)),
            js(&functor_prim::print(&d.long(t))),
            js(&functor_prim::print(&d.pure_long(t))),
            diags.join(","),
            lines.join(","),
            d.objects(t).len()
        )
    });
    OUT.with(|o| {
        let mut o = o.borrow_mut();
        *o = s.into_bytes();
        o.len()
    })
}

#[no_mangle]
pub extern "C" fn out_ptr() -> *const u8 {
    OUT.with(|o| o.borrow().as_ptr())
}

fn put(s: String) -> usize {
    OUT.with(|o| {
        let mut o = o.borrow_mut();
        *o = s.into_bytes();
        o.len()
    })
}

#[no_mangle]
pub unsafe extern "C" fn compile(ptr: *const u8, len: usize) -> usize {
    let src = input(ptr, len);
    let p = functor_core_paper::compile(&src);
    let diags: Vec<String> = p
        .diags
        .iter()
        .map(|d| format!("{{\"line\":{},\"error\":{},\"text\":{}}}", d.line, d.error, js(&d.text)))
        .collect();
    let outline: Vec<String> = p
        .outline
        .iter()
        .map(|h| format!("{{\"level\":{},\"text\":{},\"line\":{}}}", h.level, js(&h.text), h.line))
        .collect();
    put(format!(
        "{{\"html\":{},\"title\":{},\"diags\":[{}],\"outline\":[{}],\"classes\":{},\"errors\":{},\"warnings\":{}}}",
        js(&p.html),
        p.title.as_deref().map(js).unwrap_or_else(|| "null".into()),
        diags.join(","),
        outline.join(","),
        js(&p.classes),
        p.errors(),
        p.warnings()
    ))
}

#[no_mangle]
pub unsafe extern "C" fn draw(ptr: *const u8, len: usize, display: u32) -> usize {
    let src = input(ptr, len);
    let s = with(|e| {
        let d = e.defs();
        let short = d.read(&src);
        let mut errs: Vec<String> = short.diags.iter().filter(|x| x.level == Level::Error).map(|x| js(&x.text)).collect();
        let (svg, more, marks) = functor_core_layout::svg_marks(&d.expand(&short), display != 0);
        errs.extend(more.iter().map(|x| js(x)));
        format!("{{\"svg\":{},\"errors\":[{}],\"marks\":{}}}", js(&svg), errs.join(","), marks_js(&marks))
    });
    put(s)
}

#[no_mangle]
pub extern "C" fn words() -> usize {
    let s = with(|e| {
        let d = e.defs();
        let mut v: Vec<String> = d
            .defs
            .iter()
            .map(|x| format!("{{\"form\":{},\"meaning\":{}}}", js(&x.left_text), x.meaning.as_deref().map(js).unwrap_or_else(|| "null".into())))
            .collect();
        for (name, t) in &d.types {
            let _ = t;
            v.push(format!("{{\"form\":{},\"meaning\":\"a type\"}}", js(name)));
        }
        let g: Vec<String> = functor_core_glyph::names().iter().map(|n| js(n)).collect();
        format!("{{\"defs\":[{}],\"glyphs\":[{}]}}", v.join(","), g.join(","))
    });
    put(s)
}

#[no_mangle]
pub extern "C" fn std_text() -> usize {
    put(functor_defs::std_text())
}

#[no_mangle]
pub extern "C" fn std_default() -> usize {
    put(functor_defs::STD.to_string())
}

#[no_mangle]
pub unsafe extern "C" fn set_std(ptr: *const u8, len: usize) -> usize {
    let s = input(ptr, len);
    functor_defs::set_std(if s.is_empty() { None } else { Some(s) });
    ED.with(|e| *e.borrow_mut() = None);
    let d = Defs::std_with("", Box::new(functor_core_glyph::is_name));
    let rows: Vec<String> = d.diags.iter().map(|x| format!("{{\"line\":{},\"text\":{}}}", x.line, js(&x.text))).collect();
    put(format!("[{}]", rows.join(",")))
}

fn marks_js(marks: &[functor_core_layout::Mark]) -> String {
    let rows: Vec<String> = marks
        .iter()
        .map(|m| format!("[{},{},{:.0},{:.0},{:.0},{:.0}]", m.span.start, m.span.end, m.x, m.y, m.w, m.h + m.d))
        .collect();
    format!("[{}]", rows.join(","))
}

#[no_mangle]
pub unsafe extern "C" fn long_of(ptr: *const u8, len: usize) -> usize {
    let s = input(ptr, len);
    let out = with(|e| functor_prim::print(&e.defs().pure_long(&s)));
    put(out)
}

#[no_mangle]
pub unsafe extern "C" fn check_def(ptr: *const u8, len: usize) -> usize {
    let s = input(ptr, len);
    let d = defs(&s);
    let base = (functor_defs::std_text() + "\n").lines().count();
    let rows: Vec<String> = d
        .diags
        .iter()
        .filter(|x| x.line > base)
        .map(|x| format!("{{\"line\":{},\"text\":{}}}", x.line - base, js(&x.text)))
        .collect();
    put(format!("[{}]", rows.join(",")))
}
