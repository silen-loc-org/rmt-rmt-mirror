// Vararg arrays whose element is an inferred intersection: Object elements when an upper bound fits.
fun <T> count(vararg xs: T): Int = xs.size

fun sumAll(items: List<out Number>): Double {
    var s = 0.0
    for (n in items) s += n.toDouble()
    return s
}

fun takeNumbers(items: List<Number>): Int = items.size

fun main() {
    println(sumAll(listOf(1, 2.5f, 3L)))
    println(takeNumbers(listOf(1, 2.5)))
    println(takeNumbers(listOf(1, 2)))
    println(count(1, 2.5f, 3L))
    println(count(1, 2.5))
    val all: List<Number> = listOf(1, 2.5f, 3L)
    println(all.map { it.toDouble() })
}
