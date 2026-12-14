use std::cell::RefCell;

thread_local! {
    static RESULT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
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
    let bytes = std::slice::from_raw_parts(ptr, len);
    String::from_utf8_lossy(bytes).into_owned()
}

fn set_result(s: String) -> usize {
    RESULT.with(|r| {
        let mut r = r.borrow_mut();
        *r = s.into_bytes();
        r.len()
    })
}

#[no_mangle]
pub extern "C" fn result_ptr() -> *const u8 {
    RESULT.with(|r| r.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn result_len() -> usize {
    RESULT.with(|r| r.borrow().len())
}

#[no_mangle]
pub unsafe extern "C" fn compile(ptr: *const u8, len: usize) -> usize {
    let src = input(ptr, len);
    set_result(functor_paper::compile(&src).to_json())
}

#[no_mangle]
pub unsafe extern "C" fn compile_width(ptr: *const u8, len: usize, width_pt: f64) -> usize {
    let src = input(ptr, len);
    let w = if width_pt > 0.0 { Some(width_pt) } else { None };
    set_result(functor_paper::compile_width(&src, w).to_json())
}

#[no_mangle]
pub unsafe extern "C" fn compile_pdf(ptr: *const u8, len: usize) -> usize {
    let src = input(ptr, len);
    let out = functor_paper::compile_pdf(&src);
    RESULT.with(|r| {
        let mut r = r.borrow_mut();
        *r = out.pdf;
        r.len()
    })
}

#[no_mangle]
pub unsafe extern "C" fn compile_pages(ptr: *const u8, len: usize) -> usize {
    let src = input(ptr, len);
    set_result(functor_paper::compile_pages(&src))
}

#[no_mangle]
pub unsafe extern "C" fn glyph(ptr: *const u8, len: usize) -> usize {
    let recipe = input(ptr, len);
    set_result(functor_paper::glyph_svg(&recipe).unwrap_or_default())
}

#[no_mangle]
pub extern "C" fn symbols() -> usize {
    set_result(functor_paper::symbols_json())
}

#[no_mangle]
pub extern "C" fn cache_export() -> usize {
    let dirty = functor_paper::glyph::take_dirty();
    set_result(if dirty { functor_paper::glyph::export_cache() } else { String::new() })
}

#[no_mangle]
pub unsafe extern "C" fn cache_import(ptr: *const u8, len: usize) -> usize {
    functor_paper::glyph::import_cache(&input(ptr, len))
}

thread_local! {
    static SESSION: RefCell<functor_paper::incr::Session> = RefCell::new(functor_paper::incr::Session::new());
}

#[no_mangle]
pub unsafe extern "C" fn session_compile(ptr: *const u8, len: usize, width_pt: f64) -> usize {
    let src = input(ptr, len);
    let w = if width_pt > 0.0 { Some(width_pt) } else { None };
    let json = SESSION.with(|s| s.borrow_mut().compile(&src, w).to_json().to_string());
    set_result(json)
}

#[no_mangle]
pub extern "C" fn session_reset() {
    SESSION.with(|s| s.borrow_mut().reset());
}

thread_local! {
    static PAGES: RefCell<functor_paper::PageSession> = RefCell::new(functor_paper::PageSession::new());
}

#[no_mangle]
pub unsafe extern "C" fn pages_compile(ptr: *const u8, len: usize) -> usize {
    let src = input(ptr, len);
    let json = PAGES.with(|p| p.borrow_mut().compile(&src));
    set_result(json)
}

#[no_mangle]
pub extern "C" fn pages_reset() {
    PAGES.with(|p| p.borrow_mut().reset());
}

thread_local! {
    static EDIT_DOC: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

#[no_mangle]
pub unsafe extern "C" fn math_edit_doc(ptr: *const u8, len: usize) {
    let doc = input(ptr, len);
    EDIT_DOC.with(|d| *d.borrow_mut() = doc);
}

#[no_mangle]
pub unsafe extern "C" fn math_edit(ptr: *const u8, len: usize, display: i32) -> usize {
    let src = input(ptr, len);
    let out = EDIT_DOC.with(|d| functor_paper::math_edit(&d.borrow(), &src, display != 0));
    set_result(out)
}
