#[path = "ssc/corpus.rs"]
mod corpus;

#[test]
fn pinned_ssc_sources() {
    let sources = corpus::sources();
    let names = |select: fn(&corpus::Source) -> bool| {
        let mut paths: Vec<_> = sources
            .iter()
            .filter(|s| select(s))
            .map(|s| s.path.to_str().unwrap().replace('\\', "/"))
            .collect();
        paths.sort();
        paths
    };
    assert_eq!(
        names(|s| s.baseline),
        [
            "apc/apc_example.do",
            "apc/apc_ie.ado",
            "byperron/byperron.ado",
            "estout/estout.ado",
            "estout/esttab.ado",
            "freduse/_fredweb.ado",
            "ipfraking/ipfraking-examples.do",
            "ipfraking/wgtcollapse-example.do",
            "oaxaca/oaxaca.ado",
            "reghdfe/reghdfe.ado",
        ]
    );
    assert_eq!(
        names(|s| s.holdout),
        ["coefplot/coefplot.ado", "winsor2/winsor2.ado"]
    );
}
