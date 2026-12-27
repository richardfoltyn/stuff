/*
    Export the same regression with -estout- and its -esttab- wrapper.
*/
regress y x
scalar obs = e(N)
matrix coef = e(b)
matrix cov = e(V)
generate byte sample = e(sample)
assert obs == 6
assert abs(_b[x] - 2) < 1e-12 & abs(_b[_cons] - 3) < 1e-12
assert sample == (id <= 6)
estout using table.tsv, cells("b(fmt(3)) se(fmt(3))") stats(N)
matrix table = r(coefs)
esttab using table.csv, csv plain b(3) se(3)
