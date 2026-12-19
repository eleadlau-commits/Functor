use functor_core_paper::{compile, refgen};
use std::path::{Path, PathBuf};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../reference")
}

#[test]
fn generated_pages_are_current() {
    for (name, text) in [("std.fn", refgen::std_page()), ("glyphs.fn", refgen::glyph_page())] {
        let p = dir().join("gen").join(name);
        if std::env::var("UPDATE").is_ok() {
            std::fs::write(&p, &text).unwrap();
        }
        let on_disk = std::fs::read_to_string(&p).unwrap_or_default();
        assert!(on_disk == text, "{name} is old. Run `UPDATE=1 cargo test -p functor-core-paper --test reference`.");
    }
}

fn pages() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for d in [dir(), dir().join("gen")] {
        for e in std::fs::read_dir(d).unwrap() {
            let p = e.unwrap().path();
            if p.extension().is_some_and(|x| x == "fn") {
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

#[test]
fn every_page_compiles_without_problems() {
    let pages = pages();
    assert!(pages.len() >= 9, "{pages:?}");
    for p in pages {
        let src = std::fs::read_to_string(&p).unwrap();
        let out = compile(&src);
        let bad: Vec<String> = out.diags.iter().map(|d| format!("line {}: {}", d.line, d.text)).collect();
        assert!(bad.is_empty(), "{}:\n{}", p.display(), bad.join("\n"));
    }
}

#[test]
fn cheat_sheet_names_every_primitive_type_and_dot_operation() {
    let sheet = std::fs::read_to_string(dir().join("cheatsheet.fn")).unwrap();
    let defs = functor_defs::Defs::std_with("", Box::new(functor_core_glyph::is_name));
    let mut need: Vec<String> = functor_defs::PRIMITIVE_OPS.iter().map(|s| format!(".{s}")).collect();
    need.extend([".space".to_string(), ".align".to_string()]);
    need.extend(defs.types.keys().cloned());
    for line in functor_defs::STD.lines() {
        if let Some(rest) = line.strip_prefix("sym ?a.") {
            let n: String = rest.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
            need.push(format!(".{n}"));
        }
    }
    let missing: Vec<&String> = need.iter().filter(|n| !sheet.contains(n.as_str())).collect();
    assert!(missing.is_empty(), "the cheat sheet does not name {missing:?}");
}

#[test]
fn glossary_names_every_primitive_and_value_word() {
    let page = std::fs::read_to_string(dir().join("glossary.fn")).unwrap();
    let mut need: Vec<&str> = functor_defs::PRIMITIVE_OPS.to_vec();
    need.extend(functor_prim::VALUE_WORDS);
    need.extend(["space", "align", "thin", "med", "thick", "quad", "qquad", "sym", "type"]);
    let missing: Vec<&&str> = need.iter().filter(|w| !page.contains(&format!("`{w}`"))).collect();
    assert!(missing.is_empty(), "the glossary does not name {missing:?}");
}
