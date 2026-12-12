// Int operators whose right operand is a `minOf` / `maxOf` selector over a `List<Int>` (row 15u41a2): the left
// operand is spilled to a temporary local under the inlined body. Long and Double left operands, a call on the
// left, and a constant left operand.
fun sub(xs: List<Int>): Int = 9 - xs.minOf { it }

fun addMax(xs: List<Int>, a: Int): Int = a + xs.maxOf { it * 2 }

fun mulSum(xs: List<Int>, x: Int): Int = x * xs.sumOf { it }

fun longSub(xs: List<Int>, a: Long): Long = a - xs.minOf { it.toLong() }

fun dblAdd(xs: List<Int>, a: Double): Double = a + xs.maxOf { it.toDouble() }

fun callSub(xs: List<Int>, a: Int): Int = twice(a) - xs.minOf { it }

fun twice(x: Int): Int = x * 2

fun main() {
    val xs = listOf(4, 8, 2)
    println(sub(xs))
    println(addMax(xs, 3))
    println(mulSum(xs, 2))
    println(longSub(xs, 10L))
    println(dblAdd(xs, 0.5))
    println(callSub(xs, 5))
}
