/*
    Generate a quarterly series with a slope change in 2011q1.
*/
set obs 96
generate int quarter = yq(2000, 1) + _n - 1
format quarter %tq
tsset quarter

set seed 305091
generate double x = runiform(1, 3)
set seed 305092
generate double y = cond(quarter < yq(2011, 1), -1, 2) * x + rnormal(0, 0.05)
