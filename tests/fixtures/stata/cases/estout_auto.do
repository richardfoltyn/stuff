/*
    Check the two named auto regressions from the -eststo- example against
    the matrices and labeled tables from -estout- and -esttab-.
*/
eststo model1: quietly regress price weight
eststo model2: quietly regress turn weight foreign

local layout label order(foreign weight _cons) collabels(none)
estout model1 model2 using table.tsv, cells(b(fmt(4)) se(fmt(4))) ///
    stats(N, fmt(0) labels(Observations)) `layout' varlabels(_cons Constant)
matrix tsv = r(coefs)
matrix n_tsv = r(stats)
esttab model1 model2 using table.csv, csv plain b(4) se(4) ///
    `layout' mtitles(model1 model2)
matrix csv = r(coefs)
matrix n_csv = r(stats)

foreach ext in tsv csv {
    local terms : rownames `ext'
    local columns : colfullnames `ext'
    assert "`terms'" == "foreign weight _cons"
    assert "`columns'" == "model1:b model1:se model2:b model2:se"
    assert `ext'[1, 1] == .z & `ext'[1, 2] == .z

    // Keep trailing zeros and empty cells when reading the exports.
    tempname fr_table
    frame create `fr_table'
    frame `fr_table' {
        import delimited using table.`ext', varnames(1) stringcols(_all)
        unab headers : _all
        assert "`headers'" == "v1 model1 model2" & _N == 7
        assert v1[1] == "Car origin" & v1[3] == "Weight (lbs.)"
        assert v1[5] == "Constant" & v1[7] == "Observations"
        assert v1 == "" if inlist(_n, 2, 4, 6)
        assert model1[1] == "" & model1[2] == ""
    }

    forvalues i = 1/2 {
        estimates restore model`i'
        assert e(N) == 74 & n_`ext'[1, `i'] == e(N)
        frame `fr_table': assert model`i'[7] == "`e(N)'"
        foreach term of local terms {
            if `i' == 1 & "`term'" == "foreign" {
                continue
            }
            local row = rownumb(`ext', "`term'")
            assert `ext'[`row', 2 * `i' - 1] == _b[`term']
            assert `ext'[`row', 2 * `i'] == _se[`term']
            local b = string(_b[`term'], "%18.4f")
            local se = string(_se[`term'], "%18.4f")
            frame `fr_table': assert model`i'[2 * `row' - 1] == "`b'"
            frame `fr_table': assert model`i'[2 * `row'] == "`se'"
        }
    }
}

eststo clear
foreach model in model1 model2 {
    capture estimates restore `model'
    assert _rc == 111
}
