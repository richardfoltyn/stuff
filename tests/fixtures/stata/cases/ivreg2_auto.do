/*
    Check weighted partialling and first-stage diagnostics on the auto data.

    Notes:
    - Adapted from the partialling loop in cs_ivreg2_4.1.12.do by Christopher
      F Baum, Mark E Schaffer and Steven Stillman (GPL v3).
      See tests/fixtures/ssc/ivreg2/{LICENSE,NOTICE}.
*/
isid make
assert _N == 74 & weight > 0 & weight < .
local model price foreign gear_ratio (mpg = turn trunk)
local options_plain first
foreach w in plain aw fw pw iw {
    local spec = cond("`w'" == "plain", "", "[`w'=weight]")
    ivreg2 `model' `spec', `options_`w''
    matrix coef_`w' = e(b)
    matrix cov_`w' = e(V)
    generate byte sample_`w' = e(sample)
    assert sample_`w' == 1
    if "`w'" == "plain" {
        matrix first = e(first)
        scalar sargan = e(j)
        assert e(jdf) == 1 & sargan >= 0 & sargan < .
    }

    ivreg2 `model' `spec', partial(gear_ratio)
    matrix partial_coef_`w' = e(b)
    matrix partial_cov_`w' = e(V)
    assert e(sample) == sample_`w'
    foreach x in foreign mpg {
        assert reldif(_b[`x'], coef_`w'[1, "`x'"]) < 1e-7
    }
}

regress mpg foreign gear_ratio turn trunk if sample_plain
test turn trunk
assert reldif(first["F", "mpg"], r(F)) < 1e-7
