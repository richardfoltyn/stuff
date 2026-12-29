/*
    Compare local requirements files with direct -require- checks.
*/
assert _N == 0 & c(k) == 0
local ftools "ftools == 2.50.0"
local reghdfe "reghdfe >= 6.13.1"

// Only the last package's version survives in s(). Check both orders.
foreach package in ftools reghdfe {
    local first = cond("`package'" == "ftools", "`reghdfe'", "`ftools'")
    file open req using requirements.txt, write text replace
    file write req "`first'" _n "``package''" _n
    file close req

    sreturn clear
    require using requirements.txt
    assert "`s(package)'" == "`package'"
    local version "`s(version)'"
    assert "`version'" == word("``package''", 3)
    matrix versions = nullmat(versions) \ ///
        (`s(version_major)', `s(version_minor)', `s(version_patch)')

    sreturn clear
    require ``package''
    assert "`s(package)'" == "`package'" & "`s(version)'" == "`version'"
}
matrix rownames versions = ftools reghdfe
matrix colnames versions = major minor patch

// A lower exact version must fail even though it would pass as a minimum.
// The bundled ftab.ado has no version header, which matters only with strict.
local exact "ftools == 2.49.0"
local minimum "reghdfe >= 6.13.2"
local missing "stuff_missing_package"
local unversioned "ftab"
foreach check in exact minimum missing unversioned {
    file open req using failure.txt, write text replace
    file write req "`ftools'" _n "``check''" _n
    file close req

    capture noisily require ``check''
    local direct = _rc
    capture noisily require using failure.txt
    local from_file = _rc
    capture noisily require ``check'', strict
    local strict = _rc
    capture noisily require using failure.txt, strict
    local strict_file = _rc
    assert `direct' == `from_file' & `strict' == `strict_file'
    matrix codes = nullmat(codes) \ (`from_file', `strict_file')
}
matrix rownames codes = exact minimum missing unversioned
matrix colnames codes = default strict
matrix expected = (2227, 2227 \ 2226, 2226 \ 601, 601 \ 0, 2223)
assert mreldif(codes, expected) == 0
