qui sum reg, detail
reg y x [pw=w], noconstant level(90)
regress y x, noconstant /// keep
    level(`level') vce(cluster reg)
summarize x, detail separator(2)
d income, short
describe using "sum.dta", short
describe using "sum.dta", f
l reg, display
ta id, generate(reg)
tab id x, column
tab id x, g(reg)
tab id-xx, col
la de yesno 1 "d", add
label copy abc def, a
reg y x, noconstant l v(robust) other(d, nocons)
regress y x, no
regress y x, noconstant
regress y x, noconstant
logit y x, noc
logit y x, noco
logit y x, noconstant
logit y x, noconstant
probit y x, noc
probit y x, noco
probit y x, noconstant
probit y x, noconstant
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
demo, detail noconstant level(90) rep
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
