// `Long` and `Double` left operands of a `minOf` / `maxOf` selector over a `List<Int>` (row 15u41a5): kotlinc spills the
// left operand after the body's locals, rmt spills it before the body.
fun longSub(xs: List<Int>, a: Long): Long = a - xs.minOf { it.toLong() }

fun dblAdd(xs: List<Int>, a: Double): Double = a + xs.maxOf { it.toDouble() }

fun main() {
    val xs = listOf(4, 8, 2)
    println(longSub(xs, 10L))
    println(dblAdd(xs, 0.5))
}
