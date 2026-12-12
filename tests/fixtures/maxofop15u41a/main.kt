// Int operators whose operand is an inline `maxOf` / `minOf` call: `a + maxOf(b, c)`, `maxOf(b, c) + a`,
// `a * minOf(b, c)`, the 3-argument `maxOf`, Long and Double operands, a call on the left, and a
// `maxOf { }` selector on a `List<Int>` with `+ a` (row 15u41a).
fun addMax(a: Int, b: Int, c: Int): Int = a + maxOf(b, c)

fun maxAdd(a: Int, b: Int, c: Int): Int = maxOf(b, c) + a

fun mulMin(a: Int, b: Int, c: Int): Int = a * minOf(b, c)

fun max3(a: Int, b: Int, c: Int, d: Int): Int = a + maxOf(b, c, d)

fun longMax(a: Long, b: Long, c: Long): Long = a + maxOf(b, c)

fun doubleMax(a: Double, b: Double, c: Double): Double = a + maxOf(b, c)

fun callMax(a: Int, b: Int, c: Int): Int = twice(a) + maxOf(b, c)

fun twice(x: Int): Int = x * 2

fun selectMax(xs: List<Int>, a: Int): Int = xs.maxOf { it } + a

fun main() {
    println(addMax(1, 2, 3))
    println(maxAdd(1, 2, 3))
    println(mulMin(2, 5, 3))
    println(max3(1, 2, 7, 4))
    println(longMax(1L, 2L, 3L))
    println(doubleMax(1.0, 2.0, 3.0))
    println(callMax(1, 2, 3))
    println(selectMax(listOf(1, 3), 2))
}
