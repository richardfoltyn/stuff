/*
    Verify indentation inside nested blocks.
*/
foreach item in $ITEMS {
    // Loop body
    frame sample {
        forvalues i = 1/$LIMIT {
            display "`item'`i'"  // Value
        }
    }
    if `flag' {
        /* Outer
            /* nested */
        */
    }
}
