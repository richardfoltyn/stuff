/*
    Construct a regression with intercept 3, slope 2 and one excluded row.
    The residuals sum to zero and are orthogonal to x.
*/
input byte id byte group str8 name double x double y
1 1 "Ada" 1 6
2 1 "Ben" 2 5
3 1 "Cam" 3 10
4 2 "Dee" 4 10
5 2 "Eve" 5 15
6 2 "Fay" 6 14
7 2 "Guy" 7 .a
end
label define groups 1 "One" 2 "Two"
label values group groups
label variable y "Outcome"
isid id, sort
