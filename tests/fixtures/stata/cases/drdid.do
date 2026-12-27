/*
    Verify the known contrast for panel and repeated cross-section designs.
*/
drdid y, ivar(id) time(period) treatment(group) reg
scalar panel_n = e(N)
matrix panel_b = e(b)
matrix panel_v = e(V)
generate byte panel_sample = e(sample)
assert "`e(datatype)'" == "panel"
assert panel_n == 240 & panel_sample == 1
assert abs(panel_b[1, 1] - 2) < 1e-10
assert panel_v[1, 1] > 0 & !missing(panel_v[1, 1])

// In the second design each person appears in only one period.
isid person
drdid outcome, time(period) treatment(group) dripw
scalar cross_n = e(N)
matrix cross_b = e(b)
matrix cross_v = e(V)
generate byte cross_sample = e(sample)
assert "`e(datatype)'" == "rcs"
assert cross_n == 240 & cross_sample == 1
assert abs(cross_b[1, 1] - 2) < 1e-10
assert cross_v[1, 1] > 0 & !missing(cross_v[1, 1])
