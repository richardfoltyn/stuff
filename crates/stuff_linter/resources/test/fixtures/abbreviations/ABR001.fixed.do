quietly summarize reg, d
describe income
capture noisily bysort id: regress y x [pw=w], nocons l(90)
label variable reg "sum, d"
estimates store sum
return local result "d"
program define demo
    syntax [, Detail noCONStant]
    local reg "qui"
    global A "di"
    forvalues i = 1/2 {
        if 1 display "`reg'"
    }
end
#delimit ;
quietly: summarize x; generate sum = 2;
#delimit cr
summarize reg
rep x = 1
q
s reg
SU x
label va key
label var`suffix' name
`command' sum, d
reg`suffix' y x [pw=w]
qui`suffix' sum x
sum x // noqa: ABR001
// reg y x, nocons
input str8 cmd
reg
end
mata:
    sum reg
end
python:
    print("reg")
end
