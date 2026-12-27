/*
    Fit the continuous outcome with unit and period fixed effects.
*/
reghdfe y endog x, absorb(id period) vce(cluster id) residuals(resid)
scalar obs = e(N)
scalar converged = e(converged)
matrix coef = e(b)
matrix cov = e(V)
generate byte sample = e(sample)
predict double fitted, xbd
assert obs == 960 & converged == 1
assert sample == 1
assert abs(y - fitted - resid) < 1e-6
assert inrange(_b[endog], 2, 2.7)
