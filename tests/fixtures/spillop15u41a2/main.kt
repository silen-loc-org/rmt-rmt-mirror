// Int operators whose right operand is a `minOf` / `maxOf` selector over a `List<Int>` (row 15u41a2): the left
// operand is spilled to a temporary local under the inlined body, the receiver is copied to a local, and the
// result is stored as an `int` (row 15u41a4). Also the statement form, `maxOf` with a left operand, `minBy`,
// an `IntArray` and an `IntRange` receiver, a `String` receiver with a `length` selector, a `call` on the left,
// and a `println` of the operator. `minBy` (row 15u41a3) is left out: its line entry differs.
fun sub(xs: List<Int>): Int = 9 - xs.minOf { it }

fun addMax(xs: List<Int>, a: Int): Int = a + xs.maxOf { it * 2 }

fun mulSum(xs: List<Int>, x: Int): Int = x * xs.sumOf { it }

fun callSub(xs: List<Int>, a: Int): Int = twice(a) - xs.minOf { it }

fun twice(x: Int): Int = x * 2

fun stmt(xs: List<Int>): Int {
    val m = xs.minOf { it }
    return 9 - m
}

fun arr(xs: IntArray): Int = 9 - xs.minOf { it }

fun rng(n: Int): Int = 9 - (1..n).maxOf { it }

fun sel(xs: List<String>): Int = 9 - xs.minOf { it.length }

fun withRecv(xs: List<Int>, k: Int): Int = k * xs.maxOf { it } - 1

fun pr(xs: List<Int>) {
    println(9 - xs.minOf { it })
}

fun main() {
    val xs = listOf(4, 8, 2)
    println(sub(xs))
    println(addMax(xs, 3))
    println(mulSum(xs, 2))
    println(callSub(xs, 5))
    println(stmt(xs))
    println(arr(intArrayOf(5, 1)))
    println(rng(4))
    println(sel(listOf("ab", "c")))
    println(withRecv(xs, 2))
    pr(xs)
}
