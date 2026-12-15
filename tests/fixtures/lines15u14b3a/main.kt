fun total(vararg xs: Int): Int { var s = 0; for (x in xs) s += x; return s }
fun main() { println(total(1, 2, 3)); val a = intArrayOf(4, 5); println(total(*a)); println(total()) }
