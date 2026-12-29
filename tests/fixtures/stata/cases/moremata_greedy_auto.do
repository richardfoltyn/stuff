/*
    Check one-to-one propensity-score matching with and without a caliper.

    Notes:
    - Adapted from mf_mm_greedy.hlp by Ben Jann (GPL v3).
      See tests/fixtures/ssc/moremata/{LICENSE,NOTICE}.
*/
logit foreign weight mpg turn
assert e(N) == 74 & e(converged)
predict double ps, pr
assert inrange(ps, 0, 1)
generate byte domestic = 1 - foreign

mata:
real colvector absdif(real scalar t, real colvector C, arg)
{
    return(abs(C :- t))
}

void check_matches(real colvector T, real colvector C, real colvector P,
    real scalar caliper, string scalar name)
{
    real colvector p, score, distance, t, c, expected, gap, used
    real colvector T_price, C_price
    real matrix pairs
    real scalar k, i, j, total, difference

    assert(rows(P) == rows(T))
    p = selectindex(P :< .)
    assert(rows(p) > 0 & all(P[p] :== floor(P[p])))
    assert(min(P[p]) >= 1 & max(P[p]) <= rows(C))
    assert(rows(uniqrows(P[p])) == rows(p))
    score = distance = J(rows(T), 1, .)
    score[p] = C[P[p]]
    distance[p] = abs(score[p] - T[p])
    assert(max(distance[p]) <= caliper)

    // Enumerate all pairs. Within an exact distance tie, consider the
    // reported pairs first to allow any valid tie break.
    t = (1::rows(T)) # J(rows(C), 1, 1)
    c = J(rows(T), 1, 1) # (1::rows(C))
    pairs = sort((abs(T[t] - C[c]), P[t] :!= c, t, c), (1, 2, 3, 4))
    expected = gap = J(rows(T), 1, .)
    used = J(rows(C), 1, 0)
    T_price = st_data(., "price", "foreign")
    C_price = st_data(., "price", "domestic")
    total = 0
    for (k = 1; k <= rows(pairs); k++) {
        if (pairs[k, 1] > caliper) break
        i = pairs[k, 3]
        j = pairs[k, 4]
        if (expected[i] < . | used[j]) continue
        expected[i] = j
        gap[i] = pairs[k, 1]
        used[j] = 1
        total = total + T_price[i] - C_price[j]
    }
    assert(P == expected & distance == gap)
    difference = mean(T_price[p]) - mean(C_price[P[p]])
    assert(abs(difference - total / sum(used)) < 1e-10)
    st_matrix(name, (P, T, score, distance))
    st_numscalar(name + "_unmatched", rows(T) - rows(p))
    st_numscalar(name + "_difference", difference)
}

T = st_data(., "ps", "foreign")
C = st_data(., "ps", "domestic")
assert(rows(T) == 22 & rows(C) == 52)
end

set sortseed 8731
mata: P = mm_greedy(T, C, 1, ., &absdif())
mata: check_matches(T, C, P, ., "full")
set sortseed 8732
mata: P = mm_greedy(T, C, 1, 0.2, &absdif())
mata: check_matches(T, C, P, 0.2, "caliper")
assert full_unmatched == 0 & caliper_unmatched == 11
matrix colnames full = control treated_ps control_ps distance
matrix colnames caliper = control treated_ps control_ps distance
