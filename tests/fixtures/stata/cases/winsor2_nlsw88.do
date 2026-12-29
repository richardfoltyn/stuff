/*
    Check industry-specific winsorization and right-tail wage trimming
    against percentiles of the original NLSW88 observations.
*/
isid idcode, sort
assert _N == 2246
tempname fr_suffix fr_replace
frame put idcode industry wage hours, into(`fr_suffix')
frame copy `fr_suffix' `fr_replace'
frame `fr_suffix' {
    winsor2 wage hours, by(industry) suffix(_win) label
    winsor2 wage, cuts(0 99) trim
    assert _N == 2246
}
frame `fr_replace' {
    winsor2 wage hours, by(industry) replace label
    assert _N == 2246
}

frlink 1:1 idcode, frame(`fr_suffix') generate(suffixed)
frlink 1:1 idcode, frame(`fr_replace') generate(replaced)
assert !missing(suffixed, replaced)
frget wage_win hours_win wage_tr, from(suffixed)
frget wage hours, from(replaced) suffix(_replace)

// Missing industry codes form a group of their own.
levelsof industry, local(industries) missing
foreach v in wage hours {
    assert `v' == frval(suffixed, `v')
    local label : variable label `v'
    assert "`: variable label `v'_win'" == "`label'-Winsor(p1,p99)"
    assert "`: variable label `v'_replace'" == "`label'-Winsor(p1,p99)"

    clonevar expected = `v'
    foreach i of local industries {
        _pctile `v' if industry == `i' & !missing(`v'), percentiles(1 99)
        replace expected = min(max(`v', r(r1)), r(r2)) ///
            if industry == `i' & !missing(`v')
    }
    assert `v'_win == expected
    assert `v'_replace == `v'_win
    drop expected
}

_pctile wage if !missing(wage), percentiles(99)
assert wage_tr == cond(wage > r(r1), ., wage)
