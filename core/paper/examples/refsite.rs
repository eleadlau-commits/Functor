fn main() {
    let out = std::env::args().nth(1).expect("give an output file");
    let css = std::env::args().nth(2).map(|p| std::fs::read_to_string(p).unwrap()).unwrap_or_default();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../reference");
    let order = ["index", "units", "primitives", "definitions", "gen/std", "gen/glyphs", "text", "editor", "glossary", "cheatsheet", "latex"];
    let mut nav = String::new();
    let mut body = String::new();
    for name in order {
        let src = std::fs::read_to_string(dir.join(format!("{name}.fn"))).unwrap();
        let p = functor_core_paper::compile(&src);
        let id = name.replace('/', "-");
        let title = p.title.clone().unwrap_or_else(|| name.to_string());
        nav.push_str(&format!("<a href=\"#{id}\">{title}</a>"));
        body.push_str(&format!("<section id=\"{id}\" class=\"fn-paper\">{}</section>", p.html));
    }
    let html = format!("<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Functor reference</title><style>{css}\nbody{{margin:0;font-family:Georgia,serif;color:#1b1f24;background:#f6f7f9}}nav{{position:fixed;top:0;left:0;bottom:0;width:220px;overflow:auto;padding:20px 14px;background:#fff;border-right:1px solid #e3e6ea;font:14px system-ui,sans-serif}}nav a{{display:block;padding:5px 8px;color:#3f6f93;text-decoration:none;border-radius:6px}}nav a:hover{{background:#eef3f7}}main{{margin-left:248px;padding:24px}}section{{background:#fff;max-width:52em;margin:0 auto 28px;padding:40px 56px;box-shadow:0 1px 3px #0001}}@media(max-width:800px){{nav{{position:static;width:auto;border:0}}main{{margin:0;padding:8px}}section{{padding:20px}}}}@media(prefers-color-scheme:dark){{body{{background:#15181c;color:#e6e8eb}}nav,section{{background:#1d2126;border-color:#2b3036}}nav a{{color:#8fb4d1}}nav a:hover{{background:#24303a}}}}</style></head><body><nav><b>Functor reference</b>{nav}</nav><main>{body}</main></body></html>");
    std::fs::write(out, html).unwrap();
}
