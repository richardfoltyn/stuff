/*
    Build two labeled groups with ties, outliers and one extended missing.
*/
input byte id byte group str8 name double value byte weight
1 2 "Ada" 5 1
2 1 "Ben" -100 2
3 2 "Cam" .a 3
4 2 "Dee" 100 1
5 1 "Eve" 2 2
6 2 "Fay" 7 3
7 1 "Guy" 4 2
8 1 "Hal" 2 1
9 2 "Ida" 9 2
end
label define groups 1 "North" 2 "South"
label values group groups
label variable value "Observed value"
isid id, sort
