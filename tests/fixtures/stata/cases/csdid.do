/*
    Exercise -csdid- 2.x and compare group-time estimates with the simple,
    event-time and plot-ready summaries returned by its helpers.
*/
csdid y, ivar(id) time(period) gvar(cohort) method(reg) analytical pointwise
scalar obs = e(N)
scalar units = e(N_units)
matrix attgt = e(attgt)
matrix coef = e(b)
matrix cov = e(V)
generate byte sample = e(sample)
assert obs == 960 & units == 120
assert sample == 1
assert rowsof(attgt) == 24 & colsof(coef) == 21

estat simple
matrix simple = e(aggte)
matrix simple_table = r(table)
assert rowsof(simple) == 1 & !missing(simple[1, 2])

csdid_stats group
matrix groups = e(aggte)
assert rowsof(groups) == 3

estat event, window(-2 2)
matrix dynamic = e(aggte)
matrix event_table = r(table)
assert rowsof(dynamic) == 5 & dynamic[2, 1] == -1
assert dynamic[2, 2] == 0

// Check each plotted estimate and interval in the exported dataset.
csdid_plot, saving(eventplot.dta)
tempname fr_plot
frame create `fr_plot'
frame `fr_plot' {
    use eventplot.dta
    assert _N == 5 & plot_type == "aggte_dynamic"
    assert event_time == _n - 3
    assert estimate == dynamic[_n, 2]
    assert missing(ci_low) & missing(ci_high) if event_time == -1
    assert ci_low <= estimate & estimate <= ci_high & !missing(ci_high) ///
        if event_time != -1
    mkmat event_time estimate ci_low ci_high significant, matrix(plot_data)
}
