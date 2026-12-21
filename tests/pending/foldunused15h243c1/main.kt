fun lastOf(xs: Array<Int>): Int = xs.fold(0) { _, y -> y }

fun firstOf(xs: Array<Int>): Int = xs.fold(0) { a, _ -> a }

fun main() {
    val xs = arrayOf(1, 2, 3)
    println(lastOf(xs))
    println(firstOf(xs))
}
