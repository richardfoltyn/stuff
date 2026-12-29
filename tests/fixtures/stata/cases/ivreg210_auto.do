/*
    Check robust two-step GMM with a singleton indicator on the auto data.

    Notes:
    - Adapted from the singleton case in cs_ivreg210_3.1.10.do by Christopher
      F Baum, Mark E Schaffer and Steven Stillman (GPL v3).
      See tests/fixtures/ssc/ivreg210/{LICENSE,NOTICE}.
*/
isid make
assert _N == 74 & make[1] == "AMC Concord"
generate byte singleton = (_n == 1)
local model price singleton (mpg = weight turn)
local options_full ""
local options_partial partial(singleton)
foreach fit in full partial {
    ivreg210 `model', robust gmm2s `options_`fit''
    assert "`e(cmd)'" == "ivreg210" & "`e(version)'" == "03.1.10"
    matrix coef_`fit' = e(b)
    matrix cov_`fit' = e(V)
    generate byte sample_`fit' = e(sample)
    scalar se_`fit' = _se[mpg]
    scalar j_`fit' = e(j)
    scalar rank_`fit' = e(rankS)
    assert e(N) == 74 & sample_`fit' == 1
    assert e(jdf) == 1 & se_`fit' > 0 & se_`fit' < .
}

// The singular full fit leaves Hansen J missing and can change both
// the mpg coefficient and its standard error. Compare the changes by variant.
assert rank_full == 3 & j_full == .
assert rank_partial == 2 & j_partial > 0 & j_partial < .
scalar delta_mpg = _b[mpg] - coef_full[1, "mpg"]
scalar delta_se = se_partial - se_full
assert !missing(delta_mpg, delta_se)

scalar p_partial = e(jp)
ivregress 2sls `model', vce(robust)
assert e(sample) == sample_partial
estat overid
scalar score = r(score)
assert r(df) == 1 & reldif(j_partial, score) < 1e-7
assert reldif(p_partial, r(p_score)) < 1e-7
