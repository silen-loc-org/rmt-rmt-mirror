package p

fun g(x: Int) = x

fun a1(x: Int): Int = x.also { if (it != -1) g(it) }
fun a2(x: Int): Int = x.let { g(it) }
fun a3(xs: List<Int>): Int = xs.fold(0) { acc, e -> acc + e }
fun a5(x: Long): Long = x.also { if (it > 0) g(0) }
