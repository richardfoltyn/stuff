reg y  i.group##c.age L.x x1-x5 [pw = w] ,vce(cluster id)   level(95)
quietly   summarize   x   y [ aw = w+1 ] ,  detail
generate flag=inlist( x,1, 2 ) if x[pw]>0 in 1/10
replace x=A[ 1 ,2 ]+x[_n-1]
sum x [pw=weight] , d
custom   x, message(  keep   exactly  )
