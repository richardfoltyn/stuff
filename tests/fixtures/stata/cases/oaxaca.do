/*
    Reproduce the threefold and pooled decompositions in Jann (2008,
    section 4) using the 1998 Swiss Labor Market Survey.
*/
generate byte complete = !missing(lnwage, educ, exper, tenure, female)
summarize lnwage if complete & female == 0, meanonly
assert r(N) == 751
scalar mean_men = r(mean)
summarize lnwage if complete & female == 1, meanonly
assert r(N) == 683
scalar mean_women = r(mean)
scalar gap = mean_men - mean_women

oaxaca lnwage educ exper tenure, by(female)
matrix coef = e(b)
matrix cov = e(V)
generate byte sample = e(sample)
assert sample == complete
assert e(N) == 1434 & e(N_1) == 751 & e(N_2) == 683
assert abs(_b[overall:group_1] - mean_men) < 1e-10
assert abs(_b[overall:group_2] - mean_women) < 1e-10
assert abs(_b[overall:difference] - gap) < 1e-10
assert abs(_b[overall:difference] - 0.1734607) < 5e-8
assert abs(_b[overall:endowments] - 0.0852798) < 5e-8
assert abs(_b[overall:coefficients] - 0.0825630) < 5e-8
assert abs(_b[overall:interaction] - 0.0056180) < 5e-8
assert abs(_b[overall:endowments] + _b[overall:coefficients] + ///
    _b[overall:interaction] - gap) < 1e-10

oaxaca lnwage educ exper tenure, by(female) pooled
matrix coef_pooled = e(b)
matrix cov_pooled = e(V)
generate byte sample_pooled = e(sample)
assert sample_pooled == sample
assert e(N) == 1434 & e(N_1) == 751 & e(N_2) == 683
assert abs(_b[overall:group_1] - mean_men) < 1e-10
assert abs(_b[overall:group_2] - mean_women) < 1e-10
assert abs(_b[overall:difference] - gap) < 1e-10
assert abs(_b[overall:explained] - 0.0893470) < 5e-8
assert abs(_b[overall:unexplained] - 0.0841137) < 5e-8
assert abs(_b[overall:explained] + _b[overall:unexplained] - gap) < 1e-10
