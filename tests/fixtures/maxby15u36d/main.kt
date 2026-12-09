// `maxBy` and `minBy` over a `List<Int>` with a primitive element: the call's value is the erased element,
// unboxed by its caller (`val` initializers; the value is used in a condition, an addition and a template).
fun main() {
    val xs: List<Int> = listOf(4, -2, 0, 17, 9)
    val m = xs.maxBy { it }
    val n = xs.minBy { -it }
    if (m > 10) println("big $m") else println("small $m")
    val total = m + n
    println(total)
    println("$m and $n")
}
