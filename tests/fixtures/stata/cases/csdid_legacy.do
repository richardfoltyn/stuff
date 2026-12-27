/*
    Estimate -csdid- 1.x effects and reproduce the overall effect from the
    saved recentered influence functions via -csdid_stats-.
*/
set seed 302310
csdid y, ivar(id) time(period) gvar(cohort) method(reg) saverif(influence)
scalar obs = e(N)
matrix attgt = e(b_attgt)
matrix cov = e(V_attgt)
matrix cells = e(gtt)
generate byte sample = e(sample)
assert obs == 960 & sample == 1
// The estimate vector includes weights as well as group-time effects.
assert rowsof(cells) == 21 & rowsof(cov) == colsof(attgt)
assert colsof(attgt) == 2 * rowsof(cells)
mata: assert(all(st_matrix("cells")[, 4] :== 0))

estat simple
matrix simple = r(b)
matrix simple_v = r(V)
estat event, window(-2 2)
matrix dynamic = r(b)
matrix dynamic_v = r(V)
assert colsof(dynamic) == 7 & !missing(dynamic[1, 1])

tempname fr_rif
frame create `fr_rif'
frame `fr_rif' {
    use influence.dta
    csdid_stats simple
    matrix rif_b = r(b)
    matrix rif_v = r(V)
    assert abs(rif_b[1, 1] - simple[1, 1]) < 1e-8
}
