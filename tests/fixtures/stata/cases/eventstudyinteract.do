/*
    Estimate interaction-weighted effects using never-treated and last-treated
    controls. Bin the tails and omit the period before adoption.
*/
generate byte first = cond(cohort == 0, ., cohort)
generate byte never = missing(first)
generate byte last = (first == 7)
generate byte relative = period - first
generate byte lead = relative <= -2
generate byte onset = relative == 0
generate byte lag = relative >= 1 & !missing(relative)

eventstudyinteract y lead onset lag, cohort(first) control_cohort(never) ///
    absorb(id period) vce(cluster id)
scalar never_n = e(N)
matrix never_b = e(b_iw)
matrix never_v = e(V_iw)
matrix never_share = e(ff_w)
generate byte never_sample = e(sample)
assert never_n == 960 & never_sample == 1
assert abs(never_share[1, 2] - 1 / 3) < 1e-10
assert colsof(never_b) == 3 & !missing(never_b[1, 2])

// Exclude never-treated units and the periods when cohort 7 is treated.
eventstudyinteract y lead onset lag if !never & period < 7, ///
    cohort(first) control_cohort(last) absorb(id period) vce(cluster id)
scalar last_n = e(N)
matrix last_b = e(b_iw)
matrix last_v = e(V_iw)
matrix last_share = e(ff_w)
generate byte last_sample = e(sample)
assert last_n == 540 & last_sample == (!never & period < 7)
assert abs(last_share[1, 2] - 1 / 2) < 1e-10
assert colsof(last_b) == 3 & !missing(last_b[1, 2])
