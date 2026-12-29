/*
    Check the full and reduced mpg regressions in the -outreg2- help file
    against the two columns of the appended text table.
*/
local common foreign weight headroom
local extra trunk length turn displacement
local options dec(5) noaster nonotes addstat(Log Lik, e(ll)) adec(5)
regress mpg `common' `extra'
estimates store full
outreg2 using table.txt, replace ctitle(Full) `options'
regress mpg `common'
estimates store reduced
outreg2 using table.txt, append ctitle(Reduced) `options'

// Keep empty cells, parentheses and trailing zeros.
tempname fr_table
frame create `fr_table'
frame `fr_table' {
    import delimited using table.txt, varnames(2) stringcols(_all)
    unab headers : _all
    assert "`headers'" == "variables full reduced" & _N == 21
    assert variables[19] == "Observations"
    assert variables[20] == "R-squared"
    assert variables[21] == "Log Lik"
}

foreach model in full reduced {
    estimates restore `model'
    assert e(N) == 74
    local r2 = string(e(r2), "%18.5f")
    local ll = string(e(ll), "%18.5f")
    frame `fr_table': assert `model'[19] == "`e(N)'"
    frame `fr_table': assert `model'[20] == "`r2'"
    frame `fr_table': assert `model'[21] == "`ll'"

    local row = 2
    foreach term in `common' `extra' _cons {
        local label = cond("`term'" == "_cons", "Constant", "`term'")
        frame `fr_table': assert variables[`row'] == "`label'"
        frame `fr_table': assert variables[`row' + 1] == ""
        if "`model'" == "reduced" & `: list term in extra' {
            frame `fr_table': assert reduced[`row'] == ""
            frame `fr_table': assert reduced[`row' + 1] == ""
        }
        else {
            local b = string(_b[`term'], "%18.5f")
            local se = string(_se[`term'], "%18.5f")
            frame `fr_table': assert `model'[`row'] == "`b'"
            frame `fr_table': assert `model'[`row' + 1] == "(`se')"
        }
        local row = `row' + 2
    }
}
