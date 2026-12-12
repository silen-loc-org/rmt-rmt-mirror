// `Long` and `Double` left operands of a `minOf` / `maxOf` / `sumOf` selector over a `List<Int>` (row 15u41a5), and
// `Double` selectors that stay unboxed.
fun longSub(xs: List<Int>, a: Long): Long = a - xs.minOf { it.toLong() }

fun dblAdd(xs: List<Int>, a: Double): Double = a + xs.maxOf { it.toDouble() }

fun lsum(xs: List<Int>, a: Long): Long = a + xs.sumOf { it }

fun lsubInt(xs: List<Int>, a: Long): Long = a - xs.minOf { it }

fun dsel(xs: List<Int>, a: Double): Double = a - xs.minOf { it.toDouble() }

fun dsum(xs: List<Int>, a: Double): Double = a * xs.sumOf { it.toDouble() }

fun main() {
    val xs = listOf(4, 8, 2)
    println(longSub(xs, 10L))
    println(dblAdd(xs, 0.5))
    println(lsum(xs, 1L))
    println(lsubInt(xs, 5L))
    println(dsel(xs, 0.5))
    println(dsum(xs, 2.0))
}
