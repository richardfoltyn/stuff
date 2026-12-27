/*
    Verify weight type names in calls and declarations.
*/
summarize income [aw=mass]
syntax [fw iw pw/]
generate y = x[pw] + 1
display "summarize x [pw=w]"
regress y x [pw=w] // noqa: ABR003
summarize x [aweight=w]
syntax [weight]
