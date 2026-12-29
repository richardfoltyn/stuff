/*
    Compare absorbed effects with explicit indicators on the auto data.
*/
isid make
generate byte complete = !missing(price, weight, length, rep78)
regress price weight length i.rep78 if complete, vce(cluster rep78)
assert _N == 74 & e(N) == 69 & e(N_clust) == 5
assert e(sample) == complete
matrix explicit = e(b)
predict double residual if complete, residuals
predict double fitted if complete, xb

// For effects nested in clusters, -reghdfe- counts just the intercept
// and two slopes. -regress- counts a separate intercept for each group.
matrix expected = e(V)
matrix expected = expected[1..2, 1..2] * ///
    ((e(N) - e(N_clust) - 2) / (e(N) - 3))

foreach fit in plain cluster {
    local vce = cond("`fit'" == "cluster", "vce(cluster rep78)", "")
    reghdfe price weight length, absorb(rep78) `vce' residuals(resid_`fit')
    matrix coef_`fit' = e(b)
    matrix cov_`fit' = e(V)
    generate byte sample_`fit' = e(sample)
    predict double fitted_`fit', xbd
    assert e(N) == 69 & sample_`fit' == complete
    foreach x in weight length {
        assert abs(_b[`x'] - explicit[1, "`x'"]) < 1e-8
    }
    assert abs(resid_`fit' - residual) < 1e-7 if complete
    assert abs(fitted_`fit' - fitted) < 1e-7 if complete
    assert missing(resid_`fit') & missing(fitted_`fit') if !complete
}
scalar clusters = e(N_clust)
assert clusters == 5
matrix slopes = cov_cluster[1..2, 1..2]
assert mreldif(slopes, expected) < 1e-10

// Give one complete car its own level in both effects.
generate byte repair = rep78
generate byte origin = foreign
generate byte singleton = make == "AMC Concord"
replace repair = 6 if singleton
replace origin = 2 if singleton
reghdfe price weight length, absorb(repair origin)
scalar singletons = e(num_singletons)
matrix coef_two = e(b)
generate byte sample_two = e(sample)
assert e(N_full) == 69 & e(N) == 68 & singletons == 1
assert sample_two == (complete & !singleton)
regress price weight length i.repair i.origin if sample_two
assert e(sample) == sample_two
foreach x in weight length {
    assert abs(_b[`x'] - coef_two[1, "`x'"]) < 1e-8
}
