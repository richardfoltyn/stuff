/*
    Record named scalars, labeled matrices and dataset columns. Each field
    starts with its identity, shape and metadata, followed by one value per
    line. Escape text separately from the numeric and missing-value fields.
*/
mata:
string scalar stuff_escape(string scalar s)
{
    s = subinstr(s, "%", "%25")
    s = subinstr(s, char(9), "%09")
    s = subinstr(s, char(10), "%0A")
    return(subinstr(s, char(13), "%0D"))
}

void stuff_write(real scalar f, real matrix x)
{
    real scalar i, j

    assert(rows(x) > 0 & cols(x) > 0)
    for (i = 1; i <= rows(x); i++) {
        for (j = 1; j <= cols(x); j++) {
            fput(f, strtrim(strofreal(x[i, j], "%25.17e")))
        }
    }
}

void stuff_matrix(real scalar f, string scalar name)
{
    real matrix x
    string matrix stripes
    real scalar i

    x = st_matrix(name)
    fput(f, "matrix " + name)
    fput(f, strofreal(rows(x)) + " " + strofreal(cols(x)))
    stripes = st_matrixrowstripe(name) \ st_matrixcolstripe(name)
    for (i = 1; i <= rows(stripes); i++) {
        fput(f, stuff_escape(stripes[i, 1]) + char(9) +
            stuff_escape(stripes[i, 2]))
    }
    stuff_write(f, x)
}

void stuff_column(real scalar f, string scalar name)
{
    real scalar i, j
    string scalar meta, label
    real colvector codes
    string colvector labels

    j = st_varindex(name)
    assert(st_varname(j) == name & st_nobs() > 0)
    fput(f, "variable " + name)
    fput(f, strofreal(st_nobs()))
    label = st_varvaluelabel(j)
    meta = strofreal(j) + char(9) + st_vartype(j) + char(9) +
        stuff_escape(st_varformat(j)) + char(9) +
        stuff_escape(st_varlabel(j)) + char(9) + stuff_escape(label)
    if (label != "") {
        st_vlload(label, codes, labels)
        for (i = 1; i <= rows(codes); i++) {
            meta = meta + char(9) + strofreal(codes[i], "%21x") +
                char(9) + stuff_escape(labels[i])
        }
    }
    fput(f, meta)
    if (st_isnumvar(j)) {
        stuff_write(f, st_data(., j))
    }
    else {
        for (i = 1; i <= st_nobs(); i++) {
            fput(f, stuff_escape(st_sdata(i, j)))
        }
    }
}

void stuff_collect(string scalar scalars, string scalar matrices,
    string scalar variables)
{
    real scalar f, j
    string rowvector names

    f = fopen("observations.txt", "w")
    names = tokens(scalars)
    for (j = 1; j <= cols(names); j++) {
        fput(f, "scalar " + names[j])
        stuff_write(f, st_numscalar(names[j]))
    }
    names = tokens(matrices)
    for (j = 1; j <= cols(names); j++) {
        stuff_matrix(f, names[j])
    }
    names = tokens(variables)
    for (j = 1; j <= cols(names); j++) {
        stuff_column(f, names[j])
    }
    fclose(f)
}
end
