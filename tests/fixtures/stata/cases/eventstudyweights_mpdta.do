/*
    Verify binned event-study weights on the county panel against fixed
    effects regressions and the spreadsheet saved by -eventstudyweights-.
*/
isid countyreal year, sort
generate int first = cond(first_treat == 0, ., first_treat)
generate byte relative = year - first
generate byte lead = relative <= -2
generate byte onset = relative == 0
generate byte lag1 = relative == 1
generate byte lag2 = relative >= 2 & !missing(relative)
assert lead + onset + lag1 + lag2 == (!missing(first) & relative != -1)

local events lead onset lag1 lag2
eventstudyweights `events', cohort(first) rel_time(relative) ///
    absorb(countyreal year) saveweights("weights")
matrix weights = e(weights)
assert rowsof(weights) == 15 & colsof(weights) == 6
local labels : colnames weights
assert "`labels'" == "first relative `events'"

// Include cells at the omitted relative time in the auxiliary regressions.
levelsof first, local(cohorts)
local row = 0
foreach cohort of local cohorts {
    levelsof relative if first == `cohort', local(times)
    foreach time of local times {
        local ++row
        assert weights[`row', 1] == `cohort' & weights[`row', 2] == `time'
        generate byte cell = first == `cohort' & relative == `time'
        quietly areg cell `events' i.year, absorb(countyreal)
        foreach event of local events {
            assert abs(weights[`row', "`event'"] - _b[`event']) < 1e-10
        }
        drop cell
    }
}
assert `row' == rowsof(weights)

// Each column sums to one in its own bin and zero in the other bins.
mata:
w = st_matrix("weights")
t = w[, 2]
bins = (t :<= -2, t :== 0, t :== 1, t :>= 2)
assert(max(abs(bins' * w[, 3..6] - I(4))) < 1e-10)
end

tempname fr_excel
frame create `fr_excel'
frame `fr_excel' {
    import excel using weights.xlsx, firstrow
    unab headers : _all
    assert "`headers'" == "`labels'"
    mkmat _all, matrix(exported)
    assert mreldif(weights, exported) < 1e-12
}
