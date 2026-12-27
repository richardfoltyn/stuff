/*
    Break the tie in value with the row identifier. Load Factor from source
    because a fresh session has no previously compiled ftools library.
*/
include "ftools.mata", adopath
fsort value id
assert id[1] == 2 & id[9] == 3
assert id[2] == 5 & id[3] == 8
assert value >= value[_n - 1] if _n > 1
