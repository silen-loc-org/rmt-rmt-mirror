fun g(): Int = 4
fun sz(list: List<Int>) { for ((i, v) in (0 until list.size).withIndex()) println(i + v) }
fun z3() { for ((i, v) in (0 until 3).withIndex()) println(i + v) }
fun vd(n: Int, m0: Int) { var m = m0; for ((i, v) in (n downTo m).withIndex()) println(i + v) }
fun vu(n: Int, m0: Int) { var m = m0; for ((i, v) in (n until m).withIndex()) println(i + v) }
fun vs(n: Int, m0: Int) { var m = m0; for ((i, v) in (n..m).withIndex()) println(i + v) }
fun ca(n: Int) { for ((i, v) in (n..g()).withIndex()) println(i + v) }
fun cu(n: Int) { for ((i, v) in (n until g()).withIndex()) println(i + v) }
fun cd(n: Int) { for ((i, v) in (n downTo g()).withIndex()) println(i + v) }
fun zu(m: Int) { for ((i, v) in (0 until m).withIndex()) println(i + v) }
fun zv(m: Int) { var k = m; for ((i, v) in (0 until k).withIndex()) println(i + v) }
