/*
    Compare -csdid- 1.x summaries with saved county influence functions
    and reproduce wild bootstrap event bands for both control groups.
*/
isid countyreal year, sort
assert _N == 2500
by countyreal: assert _N == 5 & year == 2002 + _n
by countyreal: assert first_treat == first_treat[1]

csdid, version
assert r(version) == 1.81
drdid, version
assert r(version) == 1.91

foreach control in never notyet {
    local option = cond("`control'" == "notyet", "notyet", "")
    local seed = cond("`control'" == "notyet", 302312, 302310)
    set seed `seed'
    csdid lemp lpop, ivar(countyreal) time(year) gvar(first_treat) ///
        method(dripw) saverif(influence) replace `option'
    scalar obs_`control' = e(N)
    generate byte sample_`control' = e(sample)
    matrix attgt_`control' = e(b_attgt)
    matrix cov_`control' = e(V_attgt)
    matrix cells_`control' = e(gtt)
    assert obs_`control' == 2500 & sample_`control' == 1
    assert "`e(glev)'" == "2004 2006 2007"
    // Three cohorts and four comparisons each, followed by their weights.
    assert rowsof(cells_`control') == 12 & colsof(attgt_`control') == 24
    assert rowsof(cov_`control') == 24 & colsof(cov_`control') == 24
    mata: assert(all(st_matrix("cells_`control'")[, 4] :== 0))

    foreach summary in simple event {
        estat `summary'
        matrix `summary'_`control' = r(b)
        matrix `summary'_v_`control' = r(V)
    }
    assert colsof(simple_`control') == 1 & colsof(event_`control') == 9

    tempname fr_rif
    frame create `fr_rif'
    frame `fr_rif' {
        use influence.dta
        isid countyreal, sort
        assert _N == 500
        csdid_stats simple
        assert mreldif(simple_`control', r(b)) < 1e-10
        assert mreldif(simple_v_`control', r(V)) < 1e-10

        csdid_stats event
        matrix rif_event_v_`control' = r(V)
        assert mreldif(event_`control', r(b)) < 1e-10
        // Legacy -estat event- zeros covariances between the two averages
        // and individual periods. Compare the two diagonal blocks.
        matrix averages = event_v_`control'[1..2, 1..2]
        matrix rif_averages = rif_event_v_`control'[1..2, 1..2]
        matrix periods = event_v_`control'[3..., 3...]
        assert mreldif(averages, rif_averages) < 1e-10
        assert mreldif(periods, r(vv)) < 1e-10

        local boot_seed = `seed' + 1
        csdid_stats event, wboot(reps(99) rseed(`boot_seed'))
        matrix bands_`control' = r(cband)
        assert rowsof(bands_`control') == 9 & colsof(bands_`control') == 5
        mata: assert(!hasmissing(st_matrix("bands_`control'")))
        csdid_stats event, wboot(reps(99) rseed(`boot_seed'))
        assert mreldif(bands_`control', r(cband)) == 0
    }
}
assert cells_notyet[1, 6] > cells_never[1, 6]
