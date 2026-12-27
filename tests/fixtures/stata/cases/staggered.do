/*
    Estimate both -staggered- variants with a common event window.
    Encode never-treated units as adopting after the panel ends.
*/
generate byte first = cond(cohort == 0, 9, cohort)
foreach method in cs sa {
    staggered y, i(id) t(period) g(first) estimand(eventstudy) ///
        eventTime(0/1) return_full_vcv `method'
    scalar `method'_n = e(N)
    matrix `method'_b = e(b)
    matrix `method'_v = e(V)
    matrix `method'_time = e(eventTime)
    generate byte `method'_sample = e(sample)
    assert `method'_sample == 1
    assert colsof(`method'_b) == 2 & !missing(`method'_b[1, 1])
    assert `method'_time[1, 1] == 0 & `method'_time[2, 1] == 1
}
assert cs_n == 960 & sa_n == 960
