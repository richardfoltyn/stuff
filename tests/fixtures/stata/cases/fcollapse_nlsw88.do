/*
    Compare hours worked by industry with -collapse-, including women
    whose industry is missing.
*/
recast double hours
local stats (sum) total_hours = hours (count) valid_hours = hours ///
    (mean) mean_hours = hours
tempname fr_expected
frame put industry hours, into(`fr_expected')
frame `fr_expected' {
    collapse `stats', by(industry)
    local groups = _N
}

fcollapse `stats', by(industry)
isid industry, missok sort
assert _N == `groups' & missing(industry[_N])
frlink 1:1 industry, frame(`fr_expected') generate(expected)
assert !missing(expected)
foreach v in total_hours valid_hours mean_hours {
    assert `v' == frval(expected, `v')
}
