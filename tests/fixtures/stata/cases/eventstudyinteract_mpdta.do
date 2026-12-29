/*
    Reconstruct interaction-weighted event studies on the county panel
    and check the cohort shares against counts of county-years.
*/
isid countyreal year, sort
by countyreal: assert lpop == lpop[1]
generate int first = cond(first_treat == 0, ., first_treat)
generate byte never = missing(first)
generate byte last = first == 2007
generate byte relative = year - first
generate byte lead3 = relative <= -3
generate byte lead2 = relative == -2
generate byte onset = relative == 0
generate byte lag1 = relative == 1
generate byte lag2 = relative >= 2 & !never
assert lead3 + lead2 + onset + lag1 + lag2 == (!never & relative != -1)

local events lead3 lead2 onset lag1 lag2
local restrict_last if !never & year < 2007
local option_cov covariates(lpop)
foreach fit in never cov last {
    local control = cond("`fit'" == "last", "last", "never")
    eventstudyinteract lemp `events' `restrict_`fit'', cohort(first) ///
        control_cohort(`control') `option_`fit'' absorb(countyreal year) ///
        vce(cluster countyreal)
    generate byte sample_`fit' = e(sample)
    matrix b_`fit' = e(b_iw)
    matrix v_`fit' = e(V_iw)
    matrix effects_`fit' = e(b_interact)
    matrix shares_`fit' = e(ff_w)

    if "`fit'" == "last" {
        // The 2007 cohort remains in the sample only as controls.
        assert e(N) == 764 & e(N_clust) == 191
        assert sample_last == (first_treat != 0 & year < 2007)
        local cohorts 2004 2006
    }
    else {
        assert e(N) == 2500 & e(N_clust) == 500 & sample_`fit' == 1
        local cohorts 2004 2006 2007
    }
    if "`fit'" == "cov" {
        // County fixed effects absorb time-invariant log population.
        assert _b[lpop] == 0 & _se[lpop] == 0
        assert mreldif(b_never, b_cov) < 1e-10
        assert mreldif(v_never, v_cov) < 1e-10
    }

    foreach result in b v effects shares {
        local labels : colnames `result'_`fit'
        assert "`labels'" == "`events'"
    }
    local labels : rownames v_`fit'
    assert "`labels'" == "`events'"
    foreach result in effects shares {
        local labels : rownames `result'_`fit'
        assert "`labels'" == "`cohorts'"
    }

    foreach event of local events {
        count if sample_`fit' & !`control' & `event'
        local total = r(N)
        assert `total' > 0
        scalar iw = 0
        foreach cohort of local cohorts {
            count if sample_`fit' & first == `cohort' & `event'
            local n = r(N)
            scalar share = shares_`fit'["`cohort'", "`event'"]
            assert abs(share - `n' / `total') < 1e-10
            if `n' > 0 {
                scalar iw = iw + share * effects_`fit'["`cohort'", "`event'"]
            }
        }
        assert abs(b_`fit'[1, "`event'"] - iw) < 1e-10
    }
}
