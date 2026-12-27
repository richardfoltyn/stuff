/*
    Export a fitted model as a Word-compatible regression table.
*/
asdoc regress y x, save(table.doc) replace dec(3)
scalar obs = e(N)
matrix coef = e(b)
matrix cov = e(V)
assert obs == 6 & abs(_b[x] - 2) < 1e-12
