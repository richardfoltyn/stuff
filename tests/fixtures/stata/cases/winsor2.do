/*
    The eight nonmissing values have quartiles (2 + 2)/2 and (7 + 9)/2.
*/
winsor2 value, cuts(25 75) suffix(_winsor)
assert value_winsor == max(2, min(value, 8)) if !missing(value)
assert missing(value_winsor) if missing(value)
assert value_winsor[2] == 2 & value_winsor[4] == 8
