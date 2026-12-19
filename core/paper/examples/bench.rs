use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1).expect("give a .fn file");
    let src = std::fs::read_to_string(&path).expect("read the file");
    let t = Instant::now();
    let p = functor_core_paper::compile(&src);
    let first = t.elapsed().as_secs_f64() * 1000.0;
    if std::env::var("ONCE").is_ok() {
        println!("first {first:.2} ms, {} errors", p.errors());
        return;
    }
    let mut runs: Vec<f64> = (0..20)
        .map(|_| {
            let t = Instant::now();
            functor_core_paper::compile(&src);
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    runs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let lines: Vec<&str> = src.lines().collect();
    let mut edits: Vec<f64> = (0..20)
        .map(|k| {
            let mut e = lines.clone();
            let mid = lines.len() / 2;
            let i = (mid..lines.len()).find(|&i| lines[i].contains('$')).unwrap_or(mid);
            let l = lines[i].replacen("$", &format!("$w_{k} + "), 1);
            e[i] = &l;
            let text = e.join("\n");
            let t = Instant::now();
            functor_core_paper::compile(&text);
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    edits.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "{path}: {} lines, {} errors, {} warnings, first {first:.2} ms, median warm {:.2} ms, one formula edited {:.2} ms",
        src.lines().count(),
        p.errors(),
        p.warnings(),
        runs[runs.len() / 2],
        edits[edits.len() / 2]
    );
}
