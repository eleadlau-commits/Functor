#![allow(clippy::missing_safety_doc)]

use functor_edit::Editor;
use std::cell::RefCell;

thread_local! {
    static ED: RefCell<Editor> = RefCell::new(Editor::new(""));
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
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
pub unsafe extern "C" fn set_text(ptr: *const u8, len: usize) {
    let s = input(ptr, len);
    ED.with(|e| e.borrow_mut().set_text(&s));
}

#[no_mangle]
pub unsafe extern "C" fn add_names(ptr: *const u8, len: usize) {
    let s = input(ptr, len);
    ED.with(|e| e.borrow_mut().names_add(&s));
}

#[no_mangle]
pub unsafe extern "C" fn set_defs(ptr: *const u8, len: usize) {
    let s = input(ptr, len);
    ED.with(|e| e.borrow_mut().set_defs(&s));
}

#[no_mangle]
pub unsafe extern "C" fn key(ptr: *const u8, len: usize) {
    let s = input(ptr, len);
    ED.with(|e| e.borrow_mut().key(&s));
}

#[no_mangle]
pub extern "C" fn click(k: usize) {
    ED.with(|e| e.borrow_mut().click(k));
}

#[no_mangle]
pub unsafe extern "C" fn set_value(op: usize, arg: usize, ptr: *const u8, len: usize) {
    let s = input(ptr, len);
    ED.with(|e| e.borrow_mut().set_value(op, arg, &s));
}

#[no_mangle]
pub extern "C" fn drag(k: usize) {
    ED.with(|e| e.borrow_mut().drag(k));
}

#[no_mangle]
pub extern "C" fn seek(offset: usize) {
    ED.with(|e| e.borrow_mut().seek(offset));
}

#[no_mangle]
pub unsafe extern "C" fn paste(ptr: *const u8, len: usize) {
    let s = input(ptr, len);
    ED.with(|e| e.borrow_mut().paste(&s));
}

fn out(s: String) -> usize {
    OUT.with(|o| {
        let mut o = o.borrow_mut();
        *o = s.into_bytes();
        o.len()
    })
}

#[no_mangle]
pub extern "C" fn copy() -> usize {
    out(ED.with(|e| e.borrow().selected_text()))
}

#[no_mangle]
pub extern "C" fn cut() -> usize {
    out(ED.with(|e| e.borrow_mut().cut()))
}

#[no_mangle]
pub extern "C" fn view(flags: u32) -> usize {
    let s = ED.with(|e| e.borrow().view(flags));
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
