/*
    Check the installed version only. Never request installation.
*/
require ftools >= 2.50.0
scalar major = real("`s(version_major)'")
scalar minor = real("`s(version_minor)'")
scalar patch = real("`s(version_patch)'")
assert major == 2 & minor == 50 & patch == 0
capture noisily require ftools >= 2.50.1
scalar too_old = _rc
assert too_old == 2226
