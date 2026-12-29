/*
    Check the domestic and foreign regressions in the -coefplot- help
    example and a plot limited to two predictors.
*/
local full mpg headroom trunk length turn
local kept mpg turn
regress price `full' if foreign == 0
estimates store domestic
regress price `full' if foreign == 1
estimates store foreign

local options levels(95) nolabels nodraw
coefplot domestic foreign, drop(_cons) xline(0) generate(full_) `options'
local full_labels `"`r(labels)'"'
coefplot domestic foreign, keep(`kept') xline(0) generate(kept_) `options'
local kept_labels `"`r(labels)'"'

foreach p in full kept {
    // With nolabels, r(labels) pairs each axis position with a term name.
    local labels `"``p'_labels'"'
    local row = 0
    foreach term of local `p' {
        gettoken position labels : labels
        gettoken name labels : labels
        assert "`name'" == "`term'"
        local plot = 0
        foreach model in domestic foreign {
            local ++row
            local ++plot
            local label : label (`p'_plot) `plot'
            assert "`label'" == "`model'"
            assert `p'_plot == `plot' & round(`p'_at) == `position' in `row'

            estimates restore `model'
            scalar margin = invttail(e(df_r), 0.025) * _se[`term']
            assert `p'_df == e(df_r) in `row'
            assert `p'_b == float(_b[`term']) in `row'
            assert `p'_se == float(_se[`term']) in `row'
            assert `p'_ll1 == float(_b[`term'] - margin) in `row'
            assert `p'_ul1 == float(_b[`term'] + margin) in `row'
        }
    }
    assert `"`labels'"' == ""
    assert missing(`p'_plot) & missing(`p'_b) if _n > `row'
}
