/*
    Check two-way demeaning against both fixed-effects regressions in auto.
*/
unab originals : _all
hdfe price weight length, absorb(turn trunk) generate(RESID_) sample(retained)
scalar df_a = e(df_a)
assert e(N_hdfe) == 2 & _N == 74
cf `originals' using input.dta

foreach var in price weight length {
    assert !missing(RESID_`var') == retained
    foreach group in turn trunk {
        egen double total = total(RESID_`var') if retained, by(`group')
        assert abs(total) < 1e-4 if retained
        drop total
    }
}

regress RESID_price RESID_weight RESID_length if retained, noconstant
assert e(sample) == retained & e(N) == 65
matrix coef = e(b)

reghdfe price weight length, absorb(turn trunk)
assert e(sample) == retained & e(df_a) == df_a
matrix absorbed = e(b)

regress price weight length i.turn i.trunk if retained
assert e(sample) == retained & e(rank) == df_a + 2
foreach x in weight length {
    assert abs(coef[1, "RESID_`x'"] - absorbed[1, "`x'"]) < 1e-8
    assert abs(coef[1, "RESID_`x'"] - _b[`x']) < 1e-8
}
