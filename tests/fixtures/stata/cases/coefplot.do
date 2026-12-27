/*
    Compare the plotted slope, standard error and 95% confidence interval.
*/
regress y x
scalar stderr = _se[x]
scalar margin = invttail(e(df_r), 0.025) * stderr
coefplot, keep(x) levels(95) generate(plot_) nodraw
assert _N == 7 & abs(plot_b[1] - 2) < 1e-6
assert abs(plot_se[1] - stderr) < 1e-6
assert abs(plot_ll1[1] - (2 - margin)) < 1e-6
assert abs(plot_ul1[1] - (2 + margin)) < 1e-6
