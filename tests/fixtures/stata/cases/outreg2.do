/*
    Export regression coefficients and standard errors as a plain text table.
*/
regress y x
scalar obs = e(N)
matrix coef = e(b)
matrix cov = e(V)
assert obs == 6 & abs(_b[x] - 2) < 1e-12
outreg2 using table.txt, replace dec(3) ctitle(Model)
