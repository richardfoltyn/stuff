/*
    Read invented FRED tables from local text files and check the union
    of daily dates produced by -freduse- with the file option.
*/
local spruce "2024-02-27 12.5 2024-02-29 . 2024-03-02 -3.25"
local larch "2024-02-28 7 2024-03-02 11.25 2024-03-04 0"
local broken "2024-02-27 1"
foreach series in spruce larch broken {
    local id = upper("`series'")
    file open fred using "`series'.txt", write text
    file write fred "<header>" _n "</header>" _n "<table>" _n
    file write fred "<tr>" _n "<th>Series ID</th><td>`id'</td>" _n "</tr>" _n
    file write fred "<tr>" _n "<th>Title</th><td>`id' index</td>" _n "</tr>" _n
    file write fred "<tr>" _n "<th>Frequency</th><td>Daily</td>" _n "</tr>" _n
    file write fred "</table>" _n "<table>" _n
    local rows "``series''"
    while "`rows'" != "" {
        gettoken day rows : rows
        gettoken value rows : rows
        file write fred "<tr>" _n "<th>`day'</th><td>`value'</td>" _n "</tr>" _n
    }
    if "`series'" == "broken" {
        file write fred "<tr>" _n "<th>2024-02-28</th>" _n "</tr>" _n
    }
    file write fred "</table>" _n
    file close fred
}

// A row without a value cell fails the assertion in -_freduse2-.
capture noisily _freduse2 using "broken.txt", clear
local malformed_rc = _rc
assert `malformed_rc' == 9

// The missing observation exists in the source before the merge.
_freduse2 using "spruce.txt", clear
assert _N == 3
assert daten[1] == td(27feb2024) & SPRUCE[1] == 12.5
assert date[2] == "2024-02-29" & daten[2] == td(29feb2024) & SPRUCE[2] == .
assert daten[3] == td(02mar2024) & SPRUCE[3] == -3.25

freduse spruce larch, file clear
mata: mata which _fredifinparse()
mata: mata which _fredcleanname()
scalar malformed_rc = `malformed_rc'
isid daten
assert _N == 5 & c(k) == 4
assert date == string(daten, "%tdCCYY-NN-DD")
assert daten[1] == td(27feb2024) & SPRUCE[1] == 12.5 & LARCH[1] == .
assert daten[2] == td(28feb2024) & SPRUCE[2] == . & LARCH[2] == 7
assert daten[3] == td(29feb2024) & SPRUCE[3] == . & LARCH[3] == .
assert daten[4] == td(02mar2024) & SPRUCE[4] == -3.25 & LARCH[4] == 11.25
assert daten[5] == td(04mar2024) & SPRUCE[5] == . & LARCH[5] == 0
