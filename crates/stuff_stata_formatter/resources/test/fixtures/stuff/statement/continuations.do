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
if 1 {
    regress price /// category
mpg weight
    regress price ///
mpg /// dimensions
weight   length /// controls
i.foreign##c.turn x1-x5
    regress price /// grouped predictors
  i.foreign##(c.mpg c.turn)
    regress price /// dynamic predictors
  `controls'
}
