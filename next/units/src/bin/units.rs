use functor_units::{outline, parse, print, to_json, Level, Names};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json = args.iter().any(|a| a == "--json");
    let src: Vec<&String> = args.iter().filter(|a| *a != "--json").collect();
    if src.is_empty() {
        eprintln!("functor-units \"formula\" [--json]");
        std::process::exit(2);
    }
    let src = src.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" ");
    let names = Names::basic();
    let p = parse(&src, &names);
    if json {
        println!("{}", to_json(&p.row, &p.diags));
        return;
    }
    println!("canonical: {}", print(&p.row));
    print!("{}", outline(&p.row));
    for d in &p.diags {
        let lvl = if d.level == Level::Error {
            "error"
        } else {
            "warning"
        };
        println!("{lvl} [{}..{}]: {}", d.span.start, d.span.end, d.text);
        if let Some(h) = &d.hint {
            println!("  hint: {h}");
        }
    }
}
