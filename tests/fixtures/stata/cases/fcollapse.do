/*
    Aggregate each group, excluding the missing observation from the count.
*/
fcollapse (sum) total = value (count) valid = value, by(group)
isid group, sort
assert _N == 2 & valid == 4
assert total[1] == -92 & total[2] == 121
