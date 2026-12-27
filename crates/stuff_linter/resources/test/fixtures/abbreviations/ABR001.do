qui sum reg, d
d income
cap noi bys id: reg y x [pw=w], nocons l(90)
la var reg "sum, d"
est sto sum
ret loc result "d"
pr de demo
    syntax [, Detail noCONStant]
    loc reg "qui"
    gl A "di"
    forv i = 1/2 {
        if 1 di "`reg'"
    }
end
#delimit ;
quie: summ x; gen sum = 2;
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
