/*
    Reconstruct OLS covariances and check the moment matrices from -avar-.

    Notes:
    - Adapted from cs_avar_1.0.06.do by Christopher F Baum and Mark E Schaffer
      (GPL v3). See tests/fixtures/ssc/avar/{LICENSE,NOTICE}.
*/
// Draw 100 consecutive values per variable in the certification script's order.
set obs 100
set seed 12345
mata:
vars = st_addvar("double", ("y1", "y2", "x1", "x2"))
st_store(., vars, rowshape(runiform(400, 1), 4)')
end
generate int id1 = _n
generate int id2 = ceil(_n / 5)

quietly regress y2 x1 x2
predict double e2, residuals
quietly regress y1 x1 x2
predict double e1, residuals
quietly matrix accum XX = x1 x2
matrix Sxx = XX / r(N)
matrix Sxxi = syminv(Sxx)

// Apply the same residual degrees-of-freedom correction as -regress-.
avar e1 (x1 x2)
matrix S_classical = r(S)
matrix V_classical = syminv(Sxx * syminv(S_classical) * Sxx) / r(N)
matrix V_classical = V_classical * e(N) / e(df_r)
assert mreldif(e(V), V_classical) < 1e-7

quietly regress y1 x1 x2, vce(robust)
avar e1 (x1 x2), robust
matrix S_robust = r(S)
matrix V_robust = Sxxi * S_robust * Sxxi / r(N)
matrix V_robust = V_robust * e(N) / e(df_r)
assert mreldif(e(V), V_robust) < 1e-7

// Compare singletons and groups of five using the same outcome and rows.
sort id1
avar y1 (x1 x2), robust
matrix S_singleton = r(S)
quietly matrix opaccum A = x1 x2, opvar(y1) group(id1)
matrix A_singleton = A / r(N)
assert mreldif(S_singleton, A_singleton) < 1e-7

sort id2 id1
avar y1 (x1 x2), robust cluster(id2)
matrix S_cluster = r(S)
assert r(N) == 100 & r(N_clust) == 20
quietly matrix opaccum A = x1 x2, opvar(y1) group(id2)
matrix A_cluster = A / r(N)
assert mreldif(S_cluster, A_cluster) < 1e-7

avar (e1 e2) (x1 x2), smata(moments)
matrix S_joint = r(S)
mata: st_matrix("S_mata", moments)
assert rowsof(S_joint) == 6 & colsof(S_joint) == 6
assert mreldif(S_joint, S_mata) < 1e-7
