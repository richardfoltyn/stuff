/*
    Compare repair ratings and the order of every car with Stata's
    -levelsof- and -sort-.
*/
isid make
tempname fr_sorted
frame put rep78 make, into(`fr_sorted')
frame `fr_sorted' {
    sort rep78 make
    generate byte position = _n
}

// Force the Mata implementation on this small dataset.
foreach option in "" missing {
    levelsof rep78, local(expected) `option'
    local levels "`r(levels)'"
    flevelsof rep78, forcemata local(actual) `option'
    assert "`r(levels)'" == "`levels'"
    assert "`actual'" == "`expected'"
}

// -fsort- requires keys of the same type.
encode make, generate(make_code)
include "ftools.mata", adopath
fsort rep78 make_code
generate byte position = _n
frlink 1:1 position, frame(`fr_sorted') generate(reference)
assert _N == 74 & make == frval(reference, make)
assert rep78 == frval(reference, rep78)
