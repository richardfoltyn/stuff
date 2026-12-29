/*
    Estimate group-time effects with population controls on the Callaway
    and Sant'Anna county panel.
*/
csdid lemp lpop, ivar(countyreal) time(year) gvar(first_treat) ///
    method(reg) analytical pointwise
scalar obs = e(N)
matrix attgt = e(attgt)
matrix coef = e(b)
matrix cov = e(V)
assert obs == 2500 & rowsof(attgt) == 15
