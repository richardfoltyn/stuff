/*
    Calibrate the transit sample to population boardings and alightings.

    Notes:
    - Adapted from attempt 5 in Stanislav Kolenikov's wgtcollapse-example.do
      (GPL v3). See tests/fixtures/ssc/ipfraking/{LICENSE,NOTICE}.
*/
assert _N == 96783
tempname fr_population
frame put daypart board_id alight_id, into(`fr_population')
frame `fr_population': contract daypart board_id alight_id, freq(passengers)
keep if response == 1
assert _N == 3654
generate int personid = _n

wgtcellcollapse sequence, variables(daypart) from(2 3 4) depth(3)
levelsof board_id, local(stations_on)
levelsof alight_id, local(stations_off)
local stations : list stations_on | stations_off
wgtcellcollapse sequence, variables(board_id alight_id) ///
    from(`stations') depth(20)

// Fill empty cells, then enforce a minimum sample size per cell.
wgtcellcollapse collapse, variables(daypart board_id) mincellsize(1) ///
    zeroes(39 44 49 60) greedy maxcategory(99) ///
    generate(on_cell) saving(on.do) replace run
wgtcellcollapse collapse, variables(daypart board_id) mincellsize(20) ///
    strict feed(on_cell) saving(on.do) append run
assert "`r(failed)'" == ""

wgtcellcollapse collapse, variables(daypart alight_id) mincellsize(1) ///
    zeroes(2 40 60) greedy maxcategory(99) ///
    generate(off_cell) saving(off.do) replace run
wgtcellcollapse collapse if inlist(daypart, 4, 5) & ///
    inrange(alight_id, 49, 50), variables(daypart alight_id) mincellsize(1) ///
    feed(off_cell) zeroes(49) maxcategory(99) saving(off.do) append run
wgtcellcollapse collapse if daypart == 5 & inrange(alight_id, 1, 36), ///
    variables(daypart alight_id) mincellsize(50) strict ///
    feed(off_cell) saving(off.do) append run
wgtcellcollapse collapse if daypart == 5 & inrange(alight_id, 44, 68), ///
    variables(daypart alight_id) mincellsize(50) strict ///
    feed(off_cell) saving(off.do) append run
wgtcellcollapse collapse, variables(daypart alight_id) mincellsize(20) ///
    strict feed(off_cell) saving(off.do) append run
assert "`r(failed)'" == ""

// Replay the sample rules on the population. Use -version- to get
// the numeric column names that -ipfraking- expects from -total-.
foreach side in on off {
    bysort `side'_cell (personid): assert _N >= 20 & !missing(`side'_cell)
    frame `fr_population' {
        run `side'.do
        assert !missing(`side'_cell)
        version 14: quietly total passengers, over(`side'_cell)
        matrix `side'_target = e(b)
        matrix coleq `side'_target = _one
        matrix rownames `side'_target = `side'_cell
    }
}
assert colsof(on_target) == 42 & colsof(off_target) == 24

generate byte _one = 1
local options_raked tolerance(1e-10)
local options_linear linear
foreach method in raked linear {
    ipfraking [pweight=_one], ctotal(on_target off_target) ///
        generate(`method') double nograph `options_`method''
    assert lower("`r(flavor)'") == "`method'"
    assert r(converged) == 1 & r(badcontrols) == 0
    assert `method' > 0 & `method' < .

    // Sum each population cell independently of -total- and -ipfraking-.
    foreach side in on off {
        matrix resid_`side'_`method' = `side'_target
        local cells : colnames `side'_target
        local j = 0
        foreach cell of local cells {
            local ++j
            frame `fr_population': summarize passengers ///
                if `side'_cell == `cell', meanonly
            local target = r(sum)
            summarize `method' if `side'_cell == `cell', meanonly
            assert `target' > 0 & abs(r(sum) - `target') < 1e-9 * `target'
            matrix resid_`side'_`method'[1, `j'] = r(sum) - `target'
        }
    }
}
isid personid, sort
