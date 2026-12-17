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
}
