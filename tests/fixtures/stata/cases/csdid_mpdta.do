/*
    Check the 2004 cohort's first treatment effect against county mean
    changes for each comparison group on the Callaway and Sant'Anna panel.
*/
isid countyreal year, sort
assert _N == 2500
by countyreal: assert _N == 5 & year == 2002 + _n
by countyreal: assert first_treat == first_treat[1]
count if year == 2003 & first_treat == 0
assert r(N) == 309
count if year == 2003 & first_treat == 2004
assert r(N) == 20
count if year == 2003 & first_treat == 2006
assert r(N) == 40
count if year == 2003 & first_treat == 2007
assert r(N) == 131

by countyreal: generate double change = lemp - lemp[_n - 1] if year == 2004
summarize change if first_treat == 2004, meanonly
scalar treated = r(mean)
summarize change if first_treat != 2004, meanonly
scalar did_notyet = treated - r(mean)
summarize change if first_treat == 0, meanonly
scalar did_nevertreated = treated - r(mean)

foreach control in notyet nevertreated {
    csdid lemp, ivar(countyreal) time(year) gvar(first_treat) ///
        method(reg) analytical pointwise `control'
    matrix attgt_`control' = e(attgt)
    matrix coef_`control' = e(b)
    matrix cov_`control' = e(V)
    generate byte sample_`control' = e(sample)
    assert e(N) == 2500 & e(N_units) == 500 & sample_`control' == 1
    assert rowsof(attgt_`control') == 15
    assert abs(_b[g2004___2004_2003] - did_`control') < 1e-10
}
assert abs(did_notyet + 0.01937236) < 1e-8
assert abs(did_nevertreated + 0.01050325) < 1e-8
