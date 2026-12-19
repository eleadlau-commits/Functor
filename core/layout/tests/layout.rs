use functor_core_layout::svg;
use functor_defs::Defs;

pub fn draw(d: &Defs, s: &str, display: bool) -> (String, Vec<String>) {
    svg(&d.pure_long(s), display)
}

#[test]
fn samples_draw_without_errors() {
    let d = Defs::std();
    let mut page = String::from("<html><body style='font-size:40px'>");
    for s in [
        "x^2 + 1", "a/b", "x^2/(y + 1)", "sin(x)", "f(x)", "x.hat", "x_i^2", "sum_(i eq 1)^n i", "rt(x)", "rt_3(x + 1)",
        "(a, b; c, d).mat", "lim_(n to infty) a_n", "abs(x)", "x le y", "integral_0^1 f", "Hom(X, Y)", "a, b",
        "(a + b).p^2", "v.vec", "(x + y).bar", "A.box", "x.not", "(1, 0; 0, 1).bmat", "(x, y; z, w).cases", "-x + y",
        "R.bb^n", "g.frak", "e^(i pi) + 1 eq 0",
    ] {
        for display in [false, true] {
            let (svg, errs) = draw(&d, s, display);
            assert!(errs.is_empty(), "{s}: {errs:?}");
            assert!(svg.contains("<path"), "{s}");
            page.push_str(&format!("<p>{s} &nbsp; {svg}</p>"));
        }
    }
    page.push_str("</body></html>");
    let _ = std::fs::write(std::env::temp_dir().join("core-layout-samples.html"), page);
}

#[test]
fn diagrams_draw_arrows() {
    let d = Defs::std_with("", Box::new(|w: &str| functor_core_glyph::is_name(w)));
    let mut page = String::from("<html><body style='font-size:40px'>");
    for s in ["(A, B; C, D).cd(A ->^f B, A ->_g C, B ->^h D, C ->_k D, A = D)", "(A, B; C, D).grid.ar(A)(B)(to^f)", "(X, Y; , Z).cd(X ->^f Y, Y ->^g Z, X ->_(g f) Z)"] {
        let (svg, errs) = draw(&d, s, true);
        assert!(errs.is_empty(), "{s}: {errs:?}");
        assert!(svg.contains("<line"), "{s}");
        page.push_str(&format!("<p>{s}<br>{svg}</p>"));
    }
    let (_, errs) = draw(&d, "(A, A; C, D).cd(A -> C)", true);
    assert!(errs.iter().any(|e| e.contains("more than one cell")), "{errs:?}");
    page.push_str("</body></html>");
    let _ = std::fs::write(std::env::temp_dir().join("core-layout-cd.html"), page);
}
