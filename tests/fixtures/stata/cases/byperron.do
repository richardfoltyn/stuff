/*
    Date a slope change with -byperron- and check the full-spectrum
    optimum against separate least-squares fits for every admissible split.
*/
local trim = 0.20
local h = ceil(`trim' * _N)
local last = _N - `h'

// With nodemean, -byperron- fits the supplied regressors without a constant.
scalar best_rss = .
forvalues split = `h'/`last' {
    quietly regress y x if _n <= `split', noconstant
    scalar left_rss = e(rss)
    quietly regress y x if _n > `split', noconstant
    if left_rss + e(rss) < best_rss {
        scalar best_rss = left_rss + e(rss)
        local best = `split'
    }
}

local limits_band wl(0.1) wh(0.9)
foreach method in full trun band {
    byperron y x, method(`method') maxbreaks(1) trim(`trim') nodemean ///
        `limits_`method''
    assert "`e(method)'" == "`method'" & e(m) == 1 & e(h) == `h'
    generate byte sample_`method' = e(sample)
    assert e(N) == _N & sample_`method' == 1
    if "`method'" == "band" {
        assert e(wl) == 0.1 & e(wh) == 0.9
    }

    foreach result in supf datevec glb cv_supf cv_seq cv_dmax {
        matrix `method'_`result' = e(`result')
        assert !matmissing(`method'_`result')
    }
    scalar `method'_mseq = e(mseq)
    assert `method'_mseq == 1 & `method'_supf[1, 1] > `method'_cv_supf[2, 1]
    assert !missing(e(udmax), e(wdmax))
    local date = `method'_datevec[1, 1]
    assert `date' == floor(`date') & inrange(`date', `h', `last')
}

// The stored date indexes the last observation before the slope changes.
assert full_datevec[1, 1] == `best' & quarter[`best'] == yq(2010, 4)
assert best_rss > 0 & reldif(full_glb[1, 1], best_rss) < 1e-10

capture byperron y x, method(band) wl(0.9) wh(0.1)
assert _rc == 198
