twoway (scatter y x, msize(small)) (function y=x+1, range(1 5)), legend(off)
twoway scatter y x || line z x
matrix A = B[1,2]+I(2)
matrix B = (1,2)
