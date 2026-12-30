qui sum reg, d
reg y x [pw=w], nocons l(90)
regress y x, nocons /// keep
    lev(`level') vce(cluster reg)
summarize x, det sep(2)
d income, s
describe using "sum.dta", s
describe using "sum.dta", f
l reg, d
ta id, g(reg)
tab id x, col
tab id x, g(reg)
tab id-xx, col
la de yesno 1 "d", a
label copy abc def, a
reg y x, nocon l v(robust) other(d, nocons)
regress y x, no
regress y x, noc
regress y x, noco
logit y x, noc
logit y x, noco
logit y x, nocon
logit y x, nocons
probit y x, noc
probit y x, noco
probit y x, nocon
probit y x, nocons
sum x, d(arg)
sum x, de`suffix'
sum x, `options' d
sum x, d // noqa: ABR002
custom x, d
syntax [, Detail noCONStant]
program define demo
    version 18
    syntax [, Detail noCONStant Level(integer 95) replace]
    display "`detail' `constant' `level' `replace'"
end
demo, d nocons l(90) rep
program define ambiguous
    syntax [, Detail Density]
end
ambiguous, d
program define raw
    syntax [, Detail]
    display "`0'"
end
raw, d
program define passthrough
    syntax [, Detail *]
end
passthrough, d
program define dynamic
    syntax [, `opts']
end
dynamic, d
