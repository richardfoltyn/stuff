/*
    Generate a balanced panel with three adoption cohorts and never-treated
    controls. The shared shock makes endog endogenous, while z is excluded.
*/
set obs 960
generate int id = ceil(_n / 8)
generate byte period = mod(_n - 1, 8) + 1
generate byte cohort = cond(id > 90, 0, 3 + 2 * floor((id - 1) / 30))
generate byte treated = cohort > 0 & period >= cohort
generate double effect = treated * (1 + cohort / 5 + (period - cohort) / 4)

set seed 305071
generate double x = rnormal()
set seed 305072
generate double z = rnormal()
set seed 305073
generate double shock = rnormal()
generate double endog = 1.5 * z + 0.3 * x + shock
generate double y = 2 * endog + x + id / 100 + period / 4 + effect + shock

set seed 305074
generate int events = rpoisson(exp(0.25 + 0.2 * x + 0.1 * effect + ///
    id / 400 + period / 20))
assert events >= 0 & !missing(events)
count if events == 0
assert r(N) > 0
isid id period, sort
by id: assert _N == 8
foreach g in 0 3 5 7 {
    count if cohort == `g' & period == 1
    assert r(N) == 30
}
