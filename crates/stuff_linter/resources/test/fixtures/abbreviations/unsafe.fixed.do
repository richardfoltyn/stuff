// metadata below
*! v1.0
quietly regress y x [pweight=w], noconstant level(90)
display "`e(cmdline)'"
syntax [pweight]
