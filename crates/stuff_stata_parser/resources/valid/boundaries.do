*! metadata
#del ;
* "a;b" comment; quietly summarize x; sum y ///
 if y > 0;
#deli cr
foreach item in $ITEMS {
    di "`item'"
}
forvalues i = 1/$LIMIT {
    local value = `i'^2
}
local text `"a `"b; /* */"' c"'
local refs `no`opt''``opt''${NAME}$NAME
/* outer /* nested */ end */ count
python:
    print("end")
end
mata: f()
