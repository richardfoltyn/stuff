twoway (scatter raked_weight5 raked_weight5l, msize(small) m(oh) ) ///
    (function y=x, range(10 40)), ///
    aspect(1) xsc(r(10 40)) ysc(r(10 40)) legend(off) xtitle("Linear calibrated weight") ///
    ytitle("Raked weight")
twoway ( scatter y x ) (line z x),legend(off)
twoway scatter y x   || line z x
twoway (scatter `vars')  , legend(off)
