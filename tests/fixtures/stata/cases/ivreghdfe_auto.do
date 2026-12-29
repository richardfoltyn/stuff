/*
    Compare absorbed IV slopes and first-stage F statistics with explicit
    repair-rating indicators in the auto data.
*/
isid make
ivregress 2sls price weight i.rep78 (length = gear_ratio)
matrix explicit = e(b)
generate byte complete = e(sample)
assert _N == 74 & e(N) == 69 & complete == !missing(rep78)

regress length weight gear_ratio i.rep78 if complete
test gear_ratio
scalar first_f = r(F)

local options_plain ""
local options_tol tol(1e-6)
local options_accel accel(none)
foreach fit in plain tol accel {
    ivreghdfe price weight (length = gear_ratio), ///
        absorb(rep78) first `options_`fit''
    matrix coef_`fit' = e(b)
    matrix cov_`fit' = e(V)
    matrix first_`fit' = e(first)
    generate byte sample_`fit' = e(sample)
    assert e(N) == 69 & sample_`fit' == complete
    assert abs(first_`fit'["F", "length"] - first_f) < 1e-6
    foreach x in weight length {
        assert abs(_b[`x'] - explicit[1, "`x'"]) < 1e-6
    }
}
foreach result in coef cov first {
    assert mreldif(`result'_tol, `result'_plain) < 1e-6
    assert mreldif(`result'_accel, `result'_plain) < 1e-6
    assert mreldif(`result'_tol, `result'_accel) < 1e-6
}
