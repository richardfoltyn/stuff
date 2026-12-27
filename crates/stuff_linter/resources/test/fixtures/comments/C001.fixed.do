// Note
    // /keep
//
*! v1
    *! metadata
* keep  // noqa: C001
* noqa
* continued ///
display "still a comment"
* spans /* outer /* nested */
    */ lines
/* block
    * inner
*/
#d ;
* keep; display "same line";
#delimit cr
// final
