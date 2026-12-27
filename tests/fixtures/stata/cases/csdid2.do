/*
    Exercise -csdid2- and the Mata implementation of its postestimation
    commands, including the plot helper's returned table.
*/
set seed 302311
csdid2 y, ivar(id) time(period) gvar(cohort) method(reg) agg(attgt)
matrix attgt = e(b)
matrix cov = e(V)
assert colsof(attgt) == 21 & rowsof(cov) == 21

estat simple
matrix simple = r(b)
matrix simple_v = r(V)
assert colsof(simple) == 1 & !missing(simple[1, 1])

estat event, window(-2 2)
matrix dynamic = r(b)
matrix dynamic_v = r(V)
matrix event_table = r(table)
// The reference period is omitted from the table.
assert colsof(dynamic) == 6 & !missing(dynamic[1, 1])
csdid2_plot, name(eventplot) nodraw
matrix plot_table = r(table)
assert mreldif(event_table, plot_table) == 0
graph describe eventplot
