// Int operators with inline maxOf / minOf calls as operands (row 15u41a): both sides, Long and Double,
// a 3-argument maxOf, a call on the left, and a maxOf selector over a list with a trailing Int.
fun score(a: Int, b: Int, c: Int): Int = a * 10 + maxOf(b, c)

fun gap(a: Int, b: Int): Int = maxOf(a, b) - minOf(a, b)

fun span(a: Int, b: Int, c: Int, d: Int): Int = maxOf(a, b, c) + d

fun wide(a: Long, b: Long): Long = a + maxOf(b, 7L)

fun ratio(a: Double, b: Double): Double = minOf(a, b) * 2.0 + maxOf(a, b)

fun pick(xs: List<Int>, a: Int): Int = xs.maxOf { it } + a

fun main() {
    println(score(3, 4, 9))
    println(gap(4, 9))
    println(span(1, 6, 2, 5))
    println(wide(1L, 2L))
    println(ratio(1.5, 2.5))
    println(pick(listOf(4, 8, 2), 3))
    val n = 2
    println(n + maxOf(n, 5))
}
