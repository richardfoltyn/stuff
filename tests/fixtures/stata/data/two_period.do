/*
    Generate two cohorts with common untreated trends. The centered shocks
    leave means unchanged and give individual changes positive variance.
*/
set obs 240
generate int id = ceil(_n / 2)
generate byte period = mod(_n - 1, 2)
generate byte group = (id > 60)
generate double base = mod(id - 1, 10) - 4.5
generate double shock = mod(id - 1, 5) - 2
generate double y = 10 + base + 3 * group + period * (1 + 2 * group + shock)

// Independent cross-sections with different within-cell distributions.
generate int person = _n
generate double outcome = 10 + 3 * group + period * (1 + 2 * group) + ///
    cond(period, shock, base)
isid id period, sort
foreach g in 0 1 {
    foreach t in 0 1 {
        foreach var in y outcome {
            summarize `var' if group == `g' & period == `t', meanonly
            assert r(N) == 60
            assert r(mean) == 10 + 3 * `g' + `t' * (1 + 2 * `g')
        }
    }
}
