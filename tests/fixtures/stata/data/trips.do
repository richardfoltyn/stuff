/*
    Generate transit passengers and survey responses by trip and daypart.

    Notes:
    - Adapted from Stanislav Kolenikov's wgtcollapse-example.do (GPL v3).
      See tests/fixtures/ssc/ipfraking/{LICENSE,NOTICE}.
    - Keep the example's single random stream. The collapse rules target
      the empty sample cells produced by these draws in this order.
*/
input str16 station_name
"Alewife"
"Brookline"
"Carmenton"
"Dogville"
"East End"
"Framington"
"Grand Junction"
"High Point"
"Irvingtown"
"Johnsville"
"King Street"
"Limerick"
"Moscow City"
"Ninth Street"
"Ontario Lake"
"Picadilly Square"
"Queens Zoo"
"Redline Circle"
"Silver Spring"
"Toledo Town"
"Union Station"
end

set seed 135042
generate byte station_id = sum(1 + 8 * uniform() ^ 1.5)
generate int size = 5 + 100 * exp(rnormal() * 1.6)
replace size = size + 2345 in l
assert station_id[_N] == 69
drop station_name
tempfile fn_stations
save `fn_stations'

expand 5
bysort station_id: generate byte daypart = _n
generate int geton = size * ///
    exp(rnormal() * 0.6 + 3 * (daypart == 1) + 2 * (daypart == 3))

// Assign boardings to downstream stations, with the balance at the end.
rename station_id board_id
drop size
cross using `fn_stations'
rename station_id alight_id
keep if alight_id > board_id
egen totsize = total(size), by(board_id daypart)
generate int num_pass = geton * size / totsize * (0.6 + 0.3 * (daypart >= 4))
egen assigned = total(num_pass), by(board_id daypart)
sort board_id daypart alight_id
by board_id daypart: replace num_pass = num_pass + geton - assigned if _n == _N
assert num_pass >= 0 & num_pass < .
keep if num_pass > 0
keep board_id alight_id daypart num_pass

// Preserve the population order used for the example's response draws.
isid alight_id daypart board_id, sort
expand num_pass
generate propensity = 0.06 - 0.015 * (daypart == 1) ///
    - 0.1 / sqrt(40 + alight_id - board_id)
generate byte response = uniform() < propensity
keep board_id alight_id daypart response
