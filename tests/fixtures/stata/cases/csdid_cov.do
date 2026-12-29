/*
    Compare postestimation summaries with saved influence functions on
    the Callaway and Sant'Anna county panel, controlling for log population.
*/
csdid lemp lpop, ivar(countyreal) time(year) gvar(first_treat) ///
    method(reg) analytical pointwise saverif(county_rif.dta)
scalar obs = e(N)
matrix attgt = e(attgt)
matrix coef = e(b)
matrix cov = e(V)
generate byte sample = e(sample)
assert obs == 2500 & rowsof(attgt) == 15 & sample == 1

estat group
matrix groups = e(aggte)
assert rowsof(groups) == 3
estat event
matrix dynamic = e(aggte)
assert rowsof(dynamic) == 8

csdid_plot, saving(eventplot.dta)
tempname fr_plot
frame create `fr_plot'
frame `fr_plot' {
    use eventplot.dta
    assert _N == rowsof(dynamic) & plot_type == "aggte_dynamic"
    assert event_time == dynamic[_n, 1] & estimate == dynamic[_n, 2]
    assert missing(ci_low) & missing(ci_high) if event_time == -1
    assert ci_low <= estimate & estimate <= ci_high & !missing(ci_high) ///
        if event_time != -1
    mkmat event_time estimate ci_low ci_high significant, matrix(plot_data)
}

csdid_stats using county_rif.dta, type(group)
matrix saved_groups = e(aggte)
assert mreldif(groups, saved_groups) < 1e-10
csdid_stats using county_rif.dta, type(dynamic)
matrix saved_dynamic = e(aggte)
assert mreldif(dynamic, saved_dynamic) < 1e-10
