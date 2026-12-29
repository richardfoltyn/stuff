/*
    Compare both canonical correlations from -ranktest- and -canon-.

    Notes:
    - Adapted from cs_ranktest_2.0.03.do by Frank Kleibergen, Mark E Schaffer
      and Frank Windmeijer (GPL v3).
      See tests/fixtures/ssc/ranktest/{LICENSE,NOTICE}.
    - Use complete auto variables in place of the Klein series and check
      the pinned 2.0.04 release.
*/
ranktest, version
assert "`r(version)'" == "02.0.04"

isid make, sort
assert _N == 74 & !missing(price, mpg, weight, length, turn, trunk)
generate int test_weight = _n
local model (price mpg) (weight length turn trunk)
foreach w in plain fw aw {
    local spec = cond("`w'" == "plain", "", "[`w'=test_weight]")
    local n = cond("`w'" == "fw", _N * (_N + 1) / 2, _N)
    foreach term in cons noconstant {
        local option = cond("`term'" == "cons", "", ", noconstant")
        local fit `w'_`term'
        canon `model' `spec' `option'
        matrix corr = e(ccorr)
        assert e(N) == `n'

        ranktest `model' `spec' `option'
        matrix rk_`fit' = r(rkmatrix)
        matrix tests = nullmat(tests) \ ///
            (r(N), r(chi2), r(df), r(p), r(rank))
        local fits `fits' `fit'
        assert r(N) == `n' & r(cons) == ("`term'" == "cons")
        assert r(K1) == 2 & r(K2) == 4
        forvalues i = 1/2 {
            assert reldif(rk_`fit'[`i', 6], corr[1, `i']) < 1e-7
        }
    }
}
matrix rownames tests = `fits'
matrix colnames tests = N chi2 df p rank
