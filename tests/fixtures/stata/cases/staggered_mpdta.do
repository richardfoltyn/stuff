/*
    Compare joint and separate -staggered- estimates on the county panel
    and check that seeded Fisher inference repeats on the same build.
*/
isid countyreal year, sort
by countyreal: assert _N == 5 & year == 2002 + _n
generate int first = cond(first_treat == 0, 2008, first_treat)
local options i(countyreal) t(year) g(first) return_full_vcv

// The earliest cohort adopts in 2004, three years before the panel ends.
local joint estimand(eventstudy simple cohort calendar) eventTime(0/3)
set seed 302810
staggered lemp, `options' `joint' num_fisher(49)
matrix coef = e(b)
matrix cov = e(V)
matrix times = e(eventTime)
generate byte sample = e(sample)
assert e(N) == 2500 & sample == 1
assert colsof(coef) == 7 & !matmissing(coef) & !matmissing(cov)
matrix expected = (0 \ 1 \ 2 \ 3)
assert mreldif(times, expected) == 0

scalar sup_p = e(fisher_supt_pval)
assert inrange(sup_p, 0, 1)
foreach vce in adjusted neyman {
    matrix fisher_`vce' = e(fisher_`vce')
    forvalues i = 1/7 {
        assert inrange(fisher_`vce'[`i', 1], 0, 1)
    }
}
set seed 302810
staggered lemp, `options' `joint' num_fisher(49)
assert e(fisher_supt_pval) == sup_p
assert mreldif(e(fisher_adjusted), fisher_adjusted) == 0
assert mreldif(e(fisher_neyman), fisher_neyman) == 0
assert e(sample) == sample

foreach estimand in simple cohort calendar {
    staggered lemp, `options' estimand(`estimand')
    assert e(sample) == sample
    local k = colnumb(coef, "`estimand':first")
    assert abs(_b[first] - coef[1, `k']) < 1e-10
    assert abs(_se[first] ^ 2 - cov[`k', `k']) < 1e-10
}

staggered lemp, `options' estimand(eventstudy) eventTime(0/3)
assert e(sample) == sample
matrix event_b = coef[1, 4..7]
matrix event_v = cov[4..7, 4..7]
assert mreldif(e(b), event_b) < 1e-10
assert mreldif(e(V), event_v) < 1e-10
assert mreldif(e(eventTime), times) == 0
