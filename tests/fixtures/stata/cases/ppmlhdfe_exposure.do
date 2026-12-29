/*
    Adapt the ships example in ppmlhdfe.sthlp to a simulated count panel.
    Compare explicit and absorbed group effects before and after separation.
*/
isid id period, sort
set seed 305075
generate double service = runiform(0.5, 2.5)
generate double log_service = ln(service)
generate double log_rate = 0.3 + 0.3 * x - 0.2 * treated + id / 300
set seed 305076
generate int accidents = rpoisson(service * exp(log_rate))
assert inrange(service, 0.5, 2.5) & !missing(accidents)
by id: assert service[1] != service[2]
count if accidents == 0
assert r(N) > 0

// Give a separate group eight periods of service with no accidents.
expand 2 if id == 1, generate(zero_group)
replace id = 121 if zero_group
replace accidents = 0 if zero_group
isid id period, sort

poisson accidents x treated i.id if !zero_group, exposure(service) ///
    vce(cluster id)
assert e(converged) == 1 & e(N) == 960 & e(N_clust) == 120
assert e(sample) == !zero_group
predict double expected if e(sample), n
matrix explicit = e(b)
matrix explicit = explicit[1, 1..2]
matrix expected_cov = e(V)
// Both commands apply the same G / (G - 1) cluster correction.
matrix expected_cov = expected_cov[1..2, 1..2]

local restrict_exposure if !zero_group
local restrict_offset if !zero_group
local option_exposure exposure(service)
local option_offset offset(log_service)
local option_full exposure(service)
local option_ir exposure(service) separation(ir)

// Continue past convergence of the deviance to stabilize the saved effects.
foreach fit in exposure offset full ir {
    ppmlhdfe accidents x treated `restrict_`fit'', absorb(id) ///
        vce(cluster id) `option_`fit'' d(effects_`fit') min_ok(3)
    scalar converged_`fit' = e(converged)
    scalar separated_`fit' = e(num_separated)
    scalar singletons_`fit' = e(num_singletons)
    matrix coef_`fit' = e(b)
    matrix cov_`fit' = e(V)
    generate byte sample_`fit' = e(sample)
    predict double fitted_`fit', mu
    assert converged_`fit' == 1 & e(N) == 960 & e(N_clust) == 120
    assert sample_`fit' == !zero_group
    // The default FE check drops zero-total groups in the singleton pass.
    // With only the iterated rectifier, they count as separated instead.
    assert singletons_`fit' == cond("`fit'" == "full", 8, 0)
    assert separated_`fit' == cond("`fit'" == "ir", 8, 0)
    assert e(N_full) == 960 + separated_`fit' + singletons_`fit'
    assert missing(fitted_`fit') if zero_group
    assert reldif(fitted_`fit', expected) < 1e-7 if !zero_group
    matrix slopes = coef_`fit'[1, 1..2]
    matrix slope_cov = cov_`fit'[1..2, 1..2]
    assert mreldif(slopes, explicit) < 1e-8
    assert mreldif(slope_cov, expected_cov) < 1e-8
}

foreach fit in offset full ir {
    assert mreldif(coef_`fit', coef_exposure) < 1e-10
    assert mreldif(cov_`fit', cov_exposure) < 1e-10
    assert reldif(fitted_`fit', fitted_exposure) < 1e-10 if !zero_group
}
