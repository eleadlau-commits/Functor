use functor_core_layout::svg;
use functor_defs::Defs;

#[test]
fn common_maths_reads_without_problems() {
    let d = Defs::std_with("", Box::new(functor_core_glyph::is_name));
    for src in [
        "x in NN", "RR^n", "ZZ", "QQ", "CC", "a oplus b", "V otimes W", "a ominus b", "x odot y",
        "x notin A", "a nmid b", "A nsubseteq B", "a nequiv b", "B leftarrow A", "x uparrow", "x downarrow",
        "f'(x)", "f' = g", "f: A to B", "x^prime", "infty", "infinity", "oo", "n to oo", "partial", "nabla", "forall x", "exists y",
        "aleph_0", "e^(i pi) + 1 = 0", "lim_(x to 0) x", "integral_0^1 f(x) d x", "sum_(i = 1)^n i",
        "a pm b", "A subseteq B", "p implies q", "p iff q", "cdots", "dots", "(n; k).ch", "rt(2)",
    ] {
        let r = d.read(src);
        assert!(r.diags.is_empty(), "{src}: {:?}", r.diags.iter().map(|x| &x.text).collect::<Vec<_>>());
        let (_, errs) = svg(&d.expand(&r), false);
        assert!(errs.is_empty(), "{src}: {errs:?}");
    }
}
