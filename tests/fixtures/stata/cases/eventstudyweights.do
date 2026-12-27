/*
    Recover the weights on all 24 treated cohort-period cells. The columns
    for the event indicators must sum to one over their own event times.
*/
generate byte first = cond(cohort == 0, ., cohort)
generate byte relative = period - first
generate byte lead = relative <= -2
generate byte onset = relative == 0
generate byte lag = relative >= 1 & !missing(relative)
eventstudyweights lead onset lag, cohort(first) rel_time(relative) ///
    absorb(id period)
matrix weights = e(weights)
assert rowsof(weights) == 24 & colsof(weights) == 5
mata:
w = st_matrix("weights")
assert(abs(sum(select(w[, 3], w[, 2] :<= -2)) - 1) < 1e-8)
assert(abs(sum(select(w[, 4], w[, 2] :== 0)) - 1) < 1e-8)
assert(abs(sum(select(w[, 5], w[, 2] :>= 1)) - 1) < 1e-8)
end
