use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

pub struct StdFile {
    pub name: &'static str,
    pub title: &'static str,
    pub source: &'static str,
}

const fn file(name: &'static str, title: &'static str, source: &'static str) -> StdFile {
    StdFile { name, title, source }
}

pub const STD_FILES: &[StdFile] = &[
    file("types", "Built-in types", include_str!("../std/types.fn")),
    file("rules", "Default style rules", include_str!("../std/rules.fn")),
    file("algebra", "Groups, rings and modules", include_str!("../std/algebra.fn")),
    file("logic", "Logic, model theory and universal algebra", include_str!("../std/logic.fn")),
    file("cat", "Category theory", include_str!("../std/cat.fn")),
    file("analysis", "Analysis and topology", include_str!("../std/analysis.fn")),
    file("prob", "Probability and statistics", include_str!("../std/prob.fn")),
    file("linalg", "Linear algebra", include_str!("../std/linalg.fn")),
];

pub const STRUCTURES: &[&str] = &["vector"];

pub fn std_file(name: &str) -> Option<&'static StdFile> {
    STD_FILES.iter().find(|f| f.name == name)
}

fn store() -> &'static RwLock<HashMap<String, String>> {
    static S: OnceLock<RwLock<HashMap<String, String>>> = OnceLock::new();
    S.get_or_init(|| RwLock::new(HashMap::new()))
}

static VERSION: AtomicU64 = AtomicU64::new(0);

pub fn set_override(name: &str, source: Option<String>) -> bool {
    let Some(f) = std_file(name) else { return false };
    let mut s = store().write().unwrap_or_else(|e| e.into_inner());
    match source {
        Some(src) if src != f.source => {
            s.insert(name.to_string(), src);
        }
        _ => {
            s.remove(name);
        }
    }
    VERSION.fetch_add(1, Ordering::SeqCst);
    true
}

pub fn clear_overrides() {
    store().write().unwrap_or_else(|e| e.into_inner()).clear();
    VERSION.fetch_add(1, Ordering::SeqCst);
}

pub fn edited() -> Vec<String> {
    let s = store().read().unwrap_or_else(|e| e.into_inner());
    STD_FILES.iter().filter(|f| s.contains_key(f.name)).map(|f| f.name.to_string()).collect()
}

pub fn source(name: &str) -> Option<String> {
    let f = std_file(name)?;
    let s = store().read().unwrap_or_else(|e| e.into_inner());
    Some(s.get(name).cloned().unwrap_or_else(|| f.source.to_string()))
}

#[derive(Clone, Debug, Default)]
pub struct StdDecls {
    pub types: Vec<String>,
    pub options: Vec<(String, String, String)>,
    pub syms: Vec<(String, String)>,
}

pub fn decls() -> Arc<StdDecls> {
    static CACHE: OnceLock<Mutex<(u64, Option<Arc<StdDecls>>)>> = OnceLock::new();
    let v = VERSION.load(Ordering::SeqCst);
    let mut c = CACHE.get_or_init(|| Mutex::new((0, None))).lock().unwrap_or_else(|e| e.into_inner());
    if c.0 == v {
        if let Some(d) = &c.1 {
            return d.clone();
        }
    }
    let mut out = StdDecls::default();
    for f in STD_FILES {
        parse_into(&source(f.name).unwrap_or_default(), &mut out);
    }
    let d = Arc::new(out);
    *c = (v, Some(d.clone()));
    d
}

pub fn split_args(args: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut quoted = false;
    let mut start = 0;
    for (i, ch) in args.char_indices() {
        match ch {
            '"' => quoted = !quoted,
            ',' if !quoted => {
                out.push(&args[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&args[start..]);
    out
}

pub fn split_meaning(rest: &str) -> (&str, Option<&str>) {
    let t = rest.trim_end();
    if let Some(body) = t.strip_suffix('"') {
        if let Some(i) = body.rfind('"') {
            return (body[..i].trim_end(), Some(&body[i + 1..]));
        }
    }
    (t, None)
}

pub fn parse_into(src: &str, out: &mut StdDecls) {
    for line in src.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("type ") {
            let (rest, meaning) = split_meaning(rest);
            let (names, structure) = match rest.split_once('=') {
                Some((n, s)) => (n, Some(s.trim())),
                None => (rest, None),
            };
            for name in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
                if !out.types.iter().any(|t| t == name) {
                    out.types.push(name.to_string());
                }
                if let Some(s) = structure {
                    out.options.push((name.to_string(), "structure".into(), s.to_string()));
                }
                if let Some(m) = meaning {
                    out.options.push((name.to_string(), "meaning".into(), m.to_string()));
                }
            }
        } else if let Some(rest) = line.strip_prefix("set ") {
            let Some((target, args)) = rest.split_once('(') else { continue };
            let Some(args) = args.trim_end().strip_suffix(')') else { continue };
            for arg in split_args(args) {
                if let Some((k, v)) = arg.split_once(':') {
                    let v = v.trim();
                    let v = v.strip_prefix('"').and_then(|x| x.strip_suffix('"')).unwrap_or(v);
                    out.options.push((target.trim().to_string(), k.trim().to_string(), v.to_string()));
                }
            }
        } else if let Some(rest) = line.strip_prefix("sym ") {
            if let Some((w, r)) = rest.split_once('=') {
                out.syms.push((w.trim().to_string(), r.trim().to_string()));
            }
        }
    }
}

pub fn module_words_of(src: &str) -> Vec<(String, String)> {
    let mut d = StdDecls::default();
    parse_into(src, &mut d);
    d.syms
}

pub fn changed_lines() -> Vec<String> {
    let s = store().read().unwrap_or_else(|e| e.into_inner());
    let mut out = Vec::new();
    for f in STD_FILES {
        let Some(edit) = s.get(f.name) else { continue };
        let default: Vec<&str> = f.source.lines().map(str::trim).collect();
        for line in edit.lines().map(str::trim).filter(|l| !l.is_empty() && !default.contains(l)) {
            out.push(line.to_string());
        }
    }
    out
}

pub fn with_changes(doc: &str) -> String {
    let have: Vec<&str> = doc.lines().map(str::trim).collect();
    let add: Vec<String> = changed_lines().into_iter().filter(|l| !have.contains(&l.as_str())).collect();
    if add.is_empty() {
        return doc.to_string();
    }
    let lines: Vec<&str> = doc.lines().collect();
    let at = if lines.first().is_some_and(|l| l.trim() == "---") { lines.iter().skip(1).position(|l| l.trim() == "---").map_or(0, |i| i + 2) } else { 0 };
    let mut out: Vec<String> = lines[..at].iter().map(|l| l.to_string()).collect();
    if at > 0 {
        out.push(String::new());
    }
    out.extend(add);
    if lines.get(at).is_some_and(|l| !l.trim().is_empty()) || at == 0 {
        out.push(String::new());
    }
    out.extend(lines[at..].iter().map(|l| l.to_string()));
    let mut s = out.join("\n");
    if doc.ends_with('\n') {
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn std_files_parse() {
        let d = decls();
        assert!(d.types.iter().any(|t| t == "vec"));
        assert!(d.options.iter().any(|(t, k, v)| t == "vec" && k == "structure" && v == "vector"));
        assert!(d.options.iter().any(|(t, k, v)| t == "norm" && k == "fence" && v == "vbar.x2"));
        assert!(d.syms.iter().any(|(w, _)| w == "Ob"));
        let edit = std_file("types").unwrap().source.replace("type vec", "type v").replace("set vec(", "set v(");
        assert!(set_override("types", Some(edit)));
        assert_eq!(edited(), vec!["types".to_string()]);
        assert!(decls().types.iter().any(|t| t == "v") && !decls().types.iter().any(|t| t == "vec"));
        let out = with_changes("---\nfunctor: 1\n---\n\n$v(x)$\n");
        assert!(out.starts_with("---\nfunctor: 1\n---\n\ntype v = vector\nset v("), "{out}");
        assert!(out.ends_with("\n\n$v(x)$\n"), "{out}");
        clear_overrides();
        assert!(edited().is_empty() && decls().types.iter().any(|t| t == "vec"));
    }
}
