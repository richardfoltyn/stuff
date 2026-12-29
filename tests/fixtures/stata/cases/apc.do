/*
    Compare intrinsic and constrained Poisson fits to US female mortality.

    Notes:
    - Adapted from Sam Schulhofer-Wohl and Yang Yang's apc_example.do
      (GPL v3). See tests/fixtures/ssc/apc/{LICENSE,NOTICE}.
*/
isid age year, sort
assert _N == 184 & cohort == year - age
assert exp_f > 0 & !missing(exp_f, death_f)

local options_nr scale(x2)
local options_irls scale(dev) irls
local age "a5=a10"
local period "p1965=p1960"
local cohort "c1995=c1990"
foreach method in nr irls {
    foreach model in ie age period cohort {
        local fit `model'_`method'
        if "`model'" == "ie" {
            #delimit ;
            apc_ie death_f if age <= 90,
                age(age) period(year) cohort(cohort)
                family(poisson) link(log) exposure(exp_f)
                `options_`method''  // Pearson or deviance scaling
                ;

            // -apc_ie- posts the effects in the original coordinates.
            generate double mu_`fit' = exp_f *
                exp(_b[_cons] + el(e(b), 1, colnumb(e(b), "age_" + string(age)))
                + el(e(b), 1, colnumb(e(b), "period_" + string(year)))
                + el(e(b), 1, colnumb(e(b), "cohort_" + string(cohort))))
                if e(sample)
                ;
            #delimit cr
        }
        else {
            #delimit ;
            apc_cglim death_f if age <= 90,
                age(age) period(year) cohort(cohort)
                agepfx("_A") periodpfx("_P") cohortpfx("_C")
                family(poisson) link(log) exposure(exp_f)
                `options_`method''
                constraint("``model''")  // One equality per fit
                ;
            #delimit cr
            predict double mu_`fit' if e(sample), mu

            // Equal effects share one indicator. The two periods both
            // have zero effect because 1960 is the reference period.
            if "`model'" == "age" {
                assert missing(colnumb(e(b), "_A_5"))
                assert _A_10 == inlist(age, 5, 10) if e(sample)
            }
            if "`model'" == "period" {
                assert missing(colnumb(e(b), "_P_1960"))
                assert missing(colnumb(e(b), "_P_1965"))
            }
            if "`model'" == "cohort" {
                assert missing(colnumb(e(b), "_C_1995"))
                assert _C_1990 == inlist(cohort, 1990, 1995) if e(sample)
            }
            drop _A* _P* _C*
        }

        matrix b_`fit' = e(b)
        matrix v_`fit' = e(V)
        generate byte sample_`fit' = e(sample)
        assert e(N) == 152 & e(df) == 102 & sample_`fit' == (age <= 90)
        assert "`e(opt)'" == cond("`method'" == "nr", "ml", "irls")

        // Poisson fixes phi at one. -scale()- rescales the covariance.
        scalar phi_`fit' = e(phi)
        scalar scale_`fit' = cond("`method'" == "nr", e(dispers_p), e(dispers))
        scalar dev_`fit' = e(deviance)
        assert phi_`fit' == 1 & scale_`fit' > 0 & scale_`fit' < .

        // -apc_ie- stores its principal components as floats.
        assert abs(mu_`fit' / mu_ie_nr - 1) < 1e-6 if e(sample)
        assert abs(dev_`fit' / dev_ie_nr - 1) < 1e-6
    }
}
