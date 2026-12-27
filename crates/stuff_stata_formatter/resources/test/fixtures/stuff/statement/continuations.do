regress outcome treatment baseline income education experience, vce(cluster district) level(95)
regress y x, ///
            level(90)
generate y=1    /// first
  +2 /// second
 +3
#delim ;
regress outcome treatment baseline income education experience, vce(cluster district) level(95);
generate x=1
    +2;
#delim cr
