/*
    Check -csdid2- treatment effects, cohort and calendar summaries, and
    event windows on the Callaway and Sant'Anna county panel.
*/
isid countyreal year, sort
assert _N == 2500
by countyreal: assert _N == 5 & year == 2002 + _n
by countyreal: assert first_treat == first_treat[1]

by countyreal: generate double change = lemp - lemp[_n - 1] if year == 2004
summarize change if first_treat == 2004, meanonly
scalar treated = r(mean)
summarize change if first_treat == 0, meanonly
scalar did_never = treated - r(mean)
summarize change if first_treat == 0 | first_treat > 2004, meanonly
scalar did_notyet = treated - r(mean)

foreach control in never notyet {
    local option = cond("`control'" == "notyet", "notyet", "")
    local seed = cond("`control'" == "notyet", 302320, 302310)
    set seed `seed'
    csdid2 lemp, ivar(countyreal) time(year) gvar(first_treat) ///
        method(reg) agg(attgt) `option'
    matrix attgt_`control' = e(b)
    matrix cov_`control' = e(V)
    assert colsof(attgt_`control') == 12 & rowsof(cov_`control') == 12
    assert abs(_b[g2004:t2003_2004] - did_`control') < 1e-10

    estat group
    matrix group_`control' = r(b)
    matrix group_v_`control' = r(V)
    local labels : colnames group_`control'
    assert "`labels'" == "GAverage g2004 g2006 g2007"

    estat calendar
    matrix calendar_`control' = r(b)
    matrix calendar_v_`control' = r(V)
    local labels : colnames calendar_`control'
    assert "`labels'" == "TAverage t2004 t2005 t2006 t2007"

    // Period -1 is the omitted reference in both windows.
    estat event, window(-3 2)
    matrix wide_`control' = r(b)
    matrix wide_v_`control' = r(V)
    local labels : colnames wide_`control'
    assert "`labels'" == "Pre_avg Post_avg tm3 tm2 tp0 tp1 tp2"

    estat event, window(-2 1)
    matrix event_`control' = r(b)
    matrix event_v_`control' = r(V)
    matrix event_table_`control' = r(table)
    csdid2_plot, name(plot_`control') nodraw
    matrix plot_table_`control' = r(table)
    graph describe plot_`control'
    foreach result in event event_v event_table plot_table {
        local labels : colnames `result'_`control'
        assert "`labels'" == "Pre_avg Post_avg tm2 tp0 tp1"
    }
    matrix periods = event_`control'[1, 3..5]
    matrix periods_v = event_v_`control'[3..5, 3..5]
    matrix wide_periods = wide_`control'[1, 4..6]
    matrix wide_periods_v = wide_v_`control'[4..6, 4..6]
    assert mreldif(periods, wide_periods) < 1e-10
    assert mreldif(periods_v, wide_periods_v) < 1e-10
    matrix estimates = event_table_`control'[1, 1...]
    assert mreldif(event_`control', estimates) == 0
    assert mreldif(event_table_`control', plot_table_`control') == 0

    foreach summary in group calendar {
        local direct_seed = `seed' + cond("`summary'" == "group", 1, 2)
        set seed `direct_seed'
        csdid2 lemp, ivar(countyreal) time(year) gvar(first_treat) ///
            method(reg) agg(`summary') `option'
        local labels : colnames `summary'_`control'
        local direct_labels : colnames e(b)
        assert "`labels'" == "`direct_labels'"
        assert mreldif(`summary'_`control', e(b)) < 1e-10
        assert mreldif(`summary'_v_`control', e(V)) < 1e-10
    }
}
