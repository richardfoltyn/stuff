/*
    Compare covariate-adjusted panel and repeated cross-section estimates
    with the known effect and reproduce wild bootstrap inference.
*/
isid person
isid id period, sort
by id: assert _N == 2 & period == _n - 1

// In each period, x = 1 for a third of controls and two thirds of treated
// people. The extra unit of untreated growth at x = 1 biases raw DiD by 1/3.
generate byte x = mod(id - 1, 3) <= group
set seed 731029
generate double draw = rnormal()
egen double center = mean(draw), by(group period x)
generate double noise = draw - center
bysort group period x (id): assert _N == cond(group == x, 40, 20)

// Each cross-section has distinct people and independent draws. In the
// panel, the same person's baseline effect cancels in first differences.
generate double rcs_y = 3 * group + x + noise + period * (1 + x + 2 * group)
generate double panel_y = rcs_y + base
sort id period

// Within each x, centering makes the contrast exactly 2. A binary
// covariate saturates the regression, so allow only numerical error.
local tol = 1e-10
local ivar_panel ivar(id)
local ivar_rcs ""
foreach design in panel rcs {
    local options `ivar_`design'' time(period) treatment(group)
    drdid `design'_y x, `options' all
    matrix `design'_all_b = e(b)
    matrix `design'_all_v = e(V)
    local methods = cond("`design'" == "panel", 6, 7)
    assert colsof(`design'_all_b) == `methods'
    forvalues j = 1/`methods' {
        assert abs(`design'_all_b[1, `j'] - 2) < `tol'
        local variance = `design'_all_v[`j', `j']
        assert `variance' > 0 & !missing(`variance')
    }

    foreach method in drimp dripw reg {
        drdid `design'_y x, `options' `method'
        local fit `design'_`method'
        matrix `fit'_b = e(b)
        matrix `fit'_v = e(V)
        generate byte `fit'_sample = e(sample)
        assert e(N) == 240 & `fit'_sample == 1
        assert "`e(datatype)'" == "`design'" & "`e(method)'" == "`method'"
        assert abs(`fit'_b[1, 1] - 2) < `tol'
        assert `fit'_v[1, 1] > 0 & !missing(`fit'_v[1, 1])
        local j = colnumb(`design'_all_b, "ATET:`method'")
        assert abs(`fit'_b[1, 1] - `design'_all_b[1, `j']) < `tol'
    }
}

local bootstrap wboot(reps(99) rseed(731030))
drdid panel_y x, ivar(id) time(period) treatment(group) dripw `bootstrap'
matrix boot_b = e(b)
matrix boot_v = e(V)
matrix boot_ci = e(ciband)
assert "`e(semethod)'" == "wildboot" & "`e(datatype)'" == "panel"
assert e(N) == 240 & e(sample) == panel_dripw_sample
assert mreldif(boot_b, panel_dripw_b) < `tol'
assert boot_v[1, 1] > 0 & !missing(boot_v[1, 1])
assert boot_ci[1, 1] < 2 & 2 < boot_ci[1, 2] & !missing(boot_ci[1, 2])
drdid panel_y x, ivar(id) time(period) treatment(group) dripw `bootstrap'
assert mreldif(boot_b, e(b)) == 0
assert mreldif(boot_v, e(V)) == 0
assert mreldif(boot_ci, e(ciband)) == 0
