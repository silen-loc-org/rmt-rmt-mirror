// maxBy and minBy over a List<Int> and a List<Long>, the values used in conditions, sums and templates.
fun main() {
    val xs: List<Int> = listOf(4, -2, 0, 17, 9)
    val m = xs.maxBy { it }
    val n = xs.minBy { -it }
    if (m > 10) println("big $m") else println("small $m")
    println(m + n)
    println("$m and $n")
    val ls: List<Long> = listOf(3L, 12L, 7L)
    val big = ls.maxBy { it * 2 }
    println(big + 1)
}
