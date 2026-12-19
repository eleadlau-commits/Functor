fn main() {
    for p in std::env::args().skip(1) {
        let src = std::fs::read_to_string(&p).unwrap();
        let out = functor_core_paper::compile(&src);
        for d in &out.diags { println!("{p}:{}: {} {}", d.line, if d.error {"error"} else {"warning"}, d.text); }
    }
}
