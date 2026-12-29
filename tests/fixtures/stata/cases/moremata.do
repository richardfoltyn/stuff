/*
    Compare Moremata medians with Stata's percentiles on two local inputs.
*/
mata: st_numscalar("median_price", mm_median(st_data(., "price")))
summarize price, detail
assert median_price == r(p50)

use panel.dta, clear
mata: st_numscalar("median_x", mm_median(st_data(., "x")))
summarize x, detail
assert abs(median_x - r(p50)) < 1e-10
