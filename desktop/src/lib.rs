use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use functor_paper::glyph;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::{DialogExt, FilePath, MessageDialogButtons, MessageDialogKind};

#[derive(Default)]
struct Files {
    watchers: Mutex<HashMap<PathBuf, RecommendedWatcher>>,
    last_written: Mutex<HashMap<PathBuf, String>>,
}

#[derive(Serialize, Clone)]
struct Doc {
    path: String,
    name: String,
    text: String,
}

fn doc(path: &Path, text: String) -> Doc {
    Doc {
        path: path.to_string_lossy().into_owned(),
        name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        text,
    }
}

#[cfg(mobile)]
fn name_of(target: &FilePath) -> String {
    let raw = target.to_string();
    let mut bytes = Vec::with_capacity(raw.len());
    let mut it = raw.bytes();
    while let Some(b) = it.next() {
        if b == b'%' {
            let hex: Vec<u8> = it.by_ref().take(2).collect();
            if let Some(v) = std::str::from_utf8(&hex).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                bytes.push(v);
                continue;
            }
            bytes.push(b);
            bytes.extend(hex);
        } else {
            bytes.push(b);
        }
    }
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let last = text.rsplit(['/', ':']).next().unwrap_or_default().trim().to_string();
    if last.is_empty() || last.chars().all(|c| c.is_ascii_digit()) { "document.fn".into() } else { last }
}

#[cfg(mobile)]
fn read_any(app: &AppHandle, target: &FilePath) -> Result<Doc, String> {
    use tauri_plugin_fs::FsExt;
    let text = app.fs().read_to_string(target.clone()).map_err(|e| format!("Cannot read {}: {e}", name_of(target)))?;
    Ok(Doc { path: target.to_string(), name: name_of(target), text })
}

#[cfg(mobile)]
fn write_any(app: &AppHandle, target: &FilePath, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use tauri_plugin_fs::{FsExt, OpenOptions};
    let mut opts = OpenOptions::new();
    opts.write(true).truncate(true).create(true);
    let mut file = app.fs().open(target.clone(), opts).map_err(|e| format!("Cannot write {}: {e}", name_of(target)))?;
    file.write_all(bytes).and_then(|_| file.flush()).map_err(|e| format!("Cannot write {}: {e}", name_of(target)))
}

enum Target {
    Disk(PathBuf),
    #[cfg(mobile)]
    Uri(FilePath),
}

fn pick_save(app: &AppHandle, filter: (&str, &[&str]), name: &str) -> Option<Target> {
    let dialog = app.dialog().file().set_file_name(name);
    #[cfg(desktop)]
    let dialog = dialog.add_filter(filter.0, filter.1);
    #[cfg(mobile)]
    let _ = filter;
    match dialog.blocking_save_file()? {
        FilePath::Path(path) => Some(Target::Disk(path)),
        #[cfg(mobile)]
        uri => Some(Target::Uri(uri)),
        #[cfg(desktop)]
        uri => uri.into_path().ok().map(Target::Disk),
    }
}

fn put(app: &AppHandle, target: &Target, bytes: &[u8]) -> Result<String, String> {
    let _ = app;
    match target {
        Target::Disk(path) => {
            std::fs::write(path, bytes).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
            Ok(path.to_string_lossy().into_owned())
        }
        #[cfg(mobile)]
        Target::Uri(uri) => write_any(app, uri, bytes).map(|_| name_of(uri)),
    }
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))
}

fn std_dir(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("std"))
}

fn std_name(app: &AppHandle, path: &Path) -> Option<String> {
    let dir = std_dir(app)?;
    let dir = dir.canonicalize().unwrap_or(dir);
    let parent = path.parent()?;
    if parent.canonicalize().unwrap_or(parent.to_path_buf()) != dir {
        return None;
    }
    let name = path.file_stem()?.to_string_lossy().into_owned();
    functor_paper::stdlib::std_file(&name).map(|_| name)
}

fn load_std(app: &AppHandle) {
    let Some(dir) = std_dir(app) else { return };
    for f in functor_paper::stdlib::STD_FILES {
        if let Ok(src) = std::fs::read_to_string(dir.join(format!("{}.fn", f.name))) {
            functor_paper::stdlib::set_override(f.name, Some(src));
        }
    }
}

#[tauri::command]
fn std_files(app: AppHandle, reset: bool) -> Result<Vec<Doc>, String> {
    let dir = std_dir(&app).ok_or("No settings folder")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Cannot make {}: {e}", dir.display()))?;
    let mut out = Vec::new();
    for f in functor_paper::stdlib::STD_FILES {
        let path = dir.join(format!("{}.fn", f.name));
        if reset || !path.exists() {
            std::fs::write(&path, f.source).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
        }
        let text = read(&path)?;
        functor_paper::stdlib::set_override(f.name, Some(text.clone()));
        out.push(doc(&key(&path), text));
    }
    Ok(out)
}

#[tauri::command]
async fn export_with_std(app: AppHandle, name: String, src: String) -> Result<Option<String>, String> {
    let Some(target) = pick_save(&app, ("Functor", &["fn"]), &name) else { return Ok(None) };
    put(&app, &target, functor_paper::stdlib::with_changes(&src).as_bytes()).map(Some)
}

fn last_file_store(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("last-file.txt"))
}

fn key(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

fn watch(app: &AppHandle, files: &Files, path: &Path) -> Result<(), String> {
    let target = key(path);
    if files.watchers.lock().unwrap().contains_key(&target) {
        return Ok(());
    }
    let dir = target.parent().ok_or("The file has no folder.")?.to_path_buf();
    let handle = app.clone();
    let wanted = target.clone();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
        let Ok(event) = res else { return };
        if !matches!(event.kind, EventKind::Modify(_) | EventKind::Create(_)) {
            return;
        }
        if !event.paths.iter().any(|p| p.canonicalize().map(|c| c == wanted).unwrap_or(false)) {
            return;
        }
        let Ok(text) = std::fs::read_to_string(&wanted) else { return };
        let files = handle.state::<Files>();
        let echo = files.last_written.lock().unwrap().get(&wanted).map(|t| t == &text).unwrap_or(false);
        if !echo {
            let _ = handle.emit("file-changed", doc(&wanted, text));
        }
    })
    .map_err(|e| e.to_string())?;
    watcher.watch(&dir, RecursiveMode::NonRecursive).map_err(|e| e.to_string())?;
    files.watchers.lock().unwrap().insert(target, watcher);
    Ok(())
}

fn load(app: &AppHandle, files: &Files, path: &Path) -> Result<Doc, String> {
    let text = read(path)?;
    let path = key(path);
    watch(app, files, &path)?;
    Ok(doc(&path, text))
}

fn glyph_store(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_cache_dir().ok().map(|d| d.join("glyphs.txt"))
}

type Job = Box<dyn FnOnce() -> String + Send>;

struct Compiler(Mutex<std::sync::mpsc::Sender<(Job, std::sync::mpsc::Sender<String>)>>);

fn start_compiler(store: Option<PathBuf>) -> Compiler {
    let (tx, rx) = std::sync::mpsc::channel::<(Job, std::sync::mpsc::Sender<String>)>();
    std::thread::Builder::new()
        .name("functor-compiler".into())
        .spawn(move || {
            if let Some(text) = store.as_ref().and_then(|p| std::fs::read_to_string(p).ok()) {
                glyph::import_cache(&text);
            }
            for (job, reply) in rx {
                let _ = reply.send(job());
                if let Some(file) = store.as_ref().filter(|_| glyph::take_dirty()) {
                    let tmp = file.with_extension("tmp");
                    let _ = file
                        .parent()
                        .map_or(Ok(()), std::fs::create_dir_all)
                        .and_then(|_| std::fs::write(&tmp, glyph::export_cache()))
                        .and_then(|_| std::fs::rename(&tmp, file));
                }
            }
        })
        .expect("compiler thread");
    Compiler(Mutex::new(tx))
}

async fn on_compiler(compiler: State<'_, Compiler>, job: impl FnOnce() -> String + Send + 'static) -> Result<String, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    compiler.0.lock().unwrap().send((Box::new(job), tx)).map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || rx.recv().map_err(|e| e.to_string())).await.map_err(|e| e.to_string())?
}

fn timed(t: Instant, json: String) -> String {
    format!("{{\"nativeMs\":{},{}", t.elapsed().as_secs_f64() * 1000.0, &json[1..])
}

#[tauri::command]
async fn compile(compiler: State<'_, Compiler>, src: String, width: Option<f64>) -> Result<String, String> {
    on_compiler(compiler, move || {
        let t = Instant::now();
        let json = functor_paper::compile_width(&src, width).to_json();
        timed(t, json)
    })
    .await
}

thread_local! {
    static SESSION: std::cell::RefCell<functor_paper::incr::Session> = std::cell::RefCell::new(functor_paper::incr::Session::new());
    static PAGES: std::cell::RefCell<functor_paper::PageSession> = std::cell::RefCell::new(functor_paper::PageSession::new());
}

#[tauri::command]
async fn compile_parts(compiler: State<'_, Compiler>, src: String, width: Option<f64>, reset: bool) -> Result<String, String> {
    on_compiler(compiler, move || {
        let t = Instant::now();
        let json = SESSION.with(|s| {
            let mut s = s.borrow_mut();
            if reset {
                s.reset();
            }
            s.compile(&src, width).to_json().to_string()
        });
        timed(t, json)
    })
    .await
}

#[tauri::command]
async fn compile_pages(compiler: State<'_, Compiler>, src: String, reset: bool) -> Result<String, String> {
    on_compiler(compiler, move || {
        PAGES.with(|p| {
            let mut p = p.borrow_mut();
            if reset {
                p.reset();
            }
            p.compile(&src)
        })
    })
    .await
}

#[tauri::command]
async fn glyph(compiler: State<'_, Compiler>, recipe: String) -> Result<String, String> {
    on_compiler(compiler, move || functor_paper::glyph_svg(&recipe).unwrap_or_default()).await
}

#[derive(Default)]
struct EditDoc(Mutex<String>);

#[tauri::command]
fn math_edit_doc(state: State<EditDoc>, doc: String) {
    *state.0.lock().unwrap() = doc;
}

#[tauri::command]
async fn math_edit(compiler: State<'_, Compiler>, state: State<'_, EditDoc>, src: String, display: bool) -> Result<String, String> {
    let doc = state.0.lock().unwrap().clone();
    on_compiler(compiler, move || functor_paper::math_edit(&doc, &src, display)).await
}

#[tauri::command]
fn symbols() -> String {
    functor_paper::symbols_json()
}

#[tauri::command]
fn initial_file(app: AppHandle, files: State<Files>, last: bool) -> Option<Doc> {
    let from_args = std::env::args().skip(1).find(|a| !a.starts_with('-')).map(PathBuf::from);
    let from_store = last_file_store(&app).filter(|_| last).and_then(|s| std::fs::read_to_string(s).ok()).map(|s| PathBuf::from(s.trim()));
    from_args.into_iter().chain(from_store).find(|p| p.is_file()).and_then(|p| load(&app, &files, &p).ok())
}

#[tauri::command]
fn load_file(app: AppHandle, files: State<Files>, path: String) -> Option<Doc> {
    #[cfg(mobile)]
    if let Ok(target @ FilePath::Url(_)) = path.parse::<FilePath>() {
        return read_any(&app, &target).ok();
    }
    let path = PathBuf::from(path);
    path.is_file().then(|| load(&app, &files, &path).ok()).flatten()
}

#[tauri::command]
async fn open_file(app: AppHandle, files: State<'_, Files>) -> Result<Vec<Doc>, String> {
    #[cfg(mobile)]
    {
        let _ = &files;
        let picked = app.dialog().file().blocking_pick_files().unwrap_or_default();
        return picked.iter().map(|p| read_any(&app, p)).collect();
    }
    #[cfg(desktop)]
    {
        let picked = app.dialog().file().add_filter("Functor", &["fn"]).blocking_pick_files().unwrap_or_default();
        picked.into_iter().filter_map(|p| p.into_path().ok()).map(|path| load(&app, &files, &path)).collect()
    }
}

#[tauri::command]
fn save_file(app: AppHandle, files: State<Files>, path: String, text: String) -> Result<Doc, String> {
    #[cfg(mobile)]
    if let Ok(target @ FilePath::Url(_)) = path.parse::<FilePath>() {
        write_any(&app, &target, text.as_bytes())?;
        return Ok(Doc { path: target.to_string(), name: name_of(&target), text });
    }
    let path = PathBuf::from(path);
    files.last_written.lock().unwrap().insert(key(&path), text.clone());
    std::fs::write(&path, &text).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
    let path = key(&path);
    files.last_written.lock().unwrap().insert(path.clone(), text.clone());
    watch(&app, &files, &path)?;
    if let Some(name) = std_name(&app, &path) {
        functor_paper::stdlib::set_override(&name, Some(text.clone()));
    }
    Ok(doc(&path, text))
}

#[tauri::command]
async fn save_as(app: AppHandle, files: State<'_, Files>, name: String, text: String) -> Result<Option<Doc>, String> {
    let Some(target) = pick_save(&app, ("Functor", &["fn"]), &name) else { return Ok(None) };
    match target {
        Target::Disk(mut path) => {
            if path.extension().is_none() {
                path.set_extension("fn");
            }
            files.last_written.lock().unwrap().insert(key(&path), text.clone());
            std::fs::write(&path, &text).map_err(|e| format!("Cannot write {}: {e}", path.display()))?;
            files.last_written.lock().unwrap().insert(key(&path), text.clone());
            load(&app, &files, &path).map(Some)
        }
        #[cfg(mobile)]
        Target::Uri(uri) => {
            write_any(&app, &uri, text.as_bytes())?;
            Ok(Some(Doc { path: uri.to_string(), name: name_of(&uri), text }))
        }
    }
}

#[tauri::command]
async fn export_html(app: AppHandle, name: String, html: String) -> Result<Option<String>, String> {
    let Some(target) = pick_save(&app, ("HTML", &["html"]), &name) else { return Ok(None) };
    put(&app, &target, html.as_bytes()).map(Some)
}

#[tauri::command]
async fn export_pdf(app: AppHandle, name: String, src: String) -> Result<Option<String>, String> {
    let Some(target) = pick_save(&app, ("PDF", &["pdf"]), &name) else { return Ok(None) };
    put(&app, &target, &functor_paper::compile_pdf(&src).pdf).map(Some)
}

#[tauri::command]
fn close_file(app: AppHandle, files: State<Files>, path: String) {
    let path = key(Path::new(&path));
    files.watchers.lock().unwrap().remove(&path);
    files.last_written.lock().unwrap().remove(&path);
    if let Some(store) = last_file_store(&app) {
        let _ = std::fs::remove_file(store);
    }
}

#[tauri::command]
async fn ask_discard(app: AppHandle, name: String) -> bool {
    app.dialog()
        .message(format!("{name} has changes that are not saved. Close it and lose the changes?"))
        .title("Close tab")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom("Close without saving".into(), "Cancel".into()))
        .blocking_show()
}

#[cfg(target_os = "macos")]
fn mac_menu(app: &AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{MenuBuilder, MenuItemBuilder, SubmenuBuilder};
    let item = |id: &str, text: &str, keys: &str| MenuItemBuilder::with_id(id, text).accelerator(keys).build(app);
    let main = SubmenuBuilder::new(app, "Functor").about(None).separator().services().separator().hide().hide_others().show_all().separator().quit().build()?;
    let file = SubmenuBuilder::new(app, "File")
        .item(&item("new-tab", "New Tab", "CmdOrCtrl+T")?)
        .item(&item("open", "Open…", "CmdOrCtrl+O")?)
        .separator()
        .item(&item("close-tab", "Close Tab", "CmdOrCtrl+W")?)
        .build()?;
    let edit = SubmenuBuilder::new(app, "Edit").undo().redo().separator().cut().copy().paste().select_all().build()?;
    let window = SubmenuBuilder::new(app, "Window")
        .item(&item("next-tab", "Show Next Tab", "Ctrl+Tab")?)
        .item(&item("prev-tab", "Show Previous Tab", "Ctrl+Shift+Tab")?)
        .separator()
        .minimize()
        .fullscreen()
        .build()?;
    MenuBuilder::new(app).item(&main).item(&file).item(&edit).item(&window).build()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.menu(mac_menu);
    #[cfg(desktop)]
    let builder = builder.on_menu_event(|app, event| {
        let _ = app.emit("menu", event.id().0.clone());
    });
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(Files::default())
        .manage(EditDoc::default())
        .setup(|app| {
            load_std(app.handle());
            let store = glyph_store(app.handle());
            app.manage(start_compiler(store));
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                window.app_handle().exit(0);
            }
        })
        .invoke_handler(tauri::generate_handler![
            compile,
            compile_parts,
            compile_pages,
            glyph,
            math_edit_doc,
            math_edit,
            symbols,
            initial_file,
            load_file,
            ask_discard,
            open_file,
            save_file,
            save_as,
            export_html,
            export_pdf,
            export_with_std,
            std_files,
            close_file
        ])
        .run(tauri::generate_context!())
        .expect("Functor did not start");
}
