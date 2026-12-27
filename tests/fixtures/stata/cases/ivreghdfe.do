/*
    Check the instrument's first stage and the structural coefficient,
    absorbing unit and period fixed effects.
*/
ivreghdfe y x (endog = z), absorb(id period) robust first
scalar obs = e(N)
scalar strength = e(widstat)
matrix first = e(first)
matrix coef = e(b)
matrix cov = e(V)
generate byte sample = e(sample)
assert obs == 960 & sample == 1
assert inrange(_b[endog], 1.8, 2.2)
assert colsof(first) == 1 & inrange(strength, 100, 1e6)
