/*
    Initialize an isolated batch session. Rust provides a fresh working
    directory and a private home for each invocation.
*/
clear all
set more off
set varabbrev off
set linesize 150
set seed 921726
set sortseed 31547
set graphics off
if c(MP) {
    set processors 1
}

// Keep the installation's exclusions for the library inventory before
// redirecting writable directories into this session's scratch space.
foreach dir in site plus personal oldplace {
    local original_`dir' = c(sysdir_`dir')
}

global S_ADO "BASE"
sysdir set PLUS "`c(pwd)'/scratch/"
sysdir set PERSONAL "`c(pwd)'/scratch/"
sysdir set SITE "`c(pwd)'/scratch/"
sysdir set OLDPLACE "`c(pwd)'/scratch/"
set httpproxyhost 127.0.0.1
set httpproxyport 1
set httpproxy on

file open build using build.txt, write text
file write build "`c(stata_version)' MP=`c(MP)' SE=`c(SE)' `c(born_date)'" _n
file close build
