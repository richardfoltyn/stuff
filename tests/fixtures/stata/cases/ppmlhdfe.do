/*
    Fit count data with unit and period fixed effects, including zeros.
*/
ppmlhdfe events x treated, absorb(id period) vce(cluster id) d(effects)
scalar obs = e(N)
scalar converged = e(converged)
matrix coef = e(b)
matrix cov = e(V)
generate byte sample = e(sample)
predict double fitted, mu
assert obs == 960 & converged == 1
assert sample == 1 & fitted > 0 & !missing(fitted)
assert inrange(_b[x], 0.05, 0.4)
