/*
    Check the labeled summary tables from -asdoc- for cars priced above
    4,000 and for the full sample.
*/
local variables price mpg rep78 headroom trunk
local options label dec(2) tzok save(summary.doc)
asdoc summarize `variables' if price > 4000, `options' ///
    replace title(Cars above 4000)
asdoc summarize `variables', `options' append title(All cars)

// Each RTF cell occupies one line. Check both tables in document order.
file open table using summary.doc, read text
local filter if price > 4000
foreach title in "Cars above 4000" "All cars" {
    file read table line
    while !strpos("`line'", "\line ") {
        assert r(eof) == 0
        file read table line
    }
    assert strpos("`line'", "\line `title' ")

    quietly count `filter'
    local cars = r(N)
    foreach variable of local variables {
        local label : variable label `variable'
        file read table line
        while !strpos("`line'", "\ql { {`label'}}\cell") {
            assert r(eof) == 0
            file read table line
        }

        quietly summarize `variable' `filter'
        local n = r(N)
        assert (`n' < `cars') == ("`variable'" == "rep78")
        foreach stat in mean sd min max {
            local `stat' = string(r(`stat'), "%18.2f")
        }
        foreach value in `n' `mean' `sd' `min' `max' {
            file read table line
            assert "`line'" == "\qr {{`value'}}\cell"
        }
    }
    local filter
}
file close table
