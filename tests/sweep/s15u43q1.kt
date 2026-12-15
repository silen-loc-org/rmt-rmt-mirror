// Inline calls with lambdas as the last argument, and as the receiver of a conversion, on the same line as the call.
fun f(x: Int): Int = x + 1

fun g(list: List<Int>): Int {
    val s = f(list.sumOf { it })
    return s
}

fun h(list: List<Int>): Long {
    return list.sumOf { it }.toLong()
}

fun k(list: List<Int>): Int {
    val s = f(list.map { it }.count())
    return s
}

fun n(list: List<Int>): Int {
    return f(list.count {
        it > 0
    })
}

class Box(val items: List<Int>) {
    fun total(scale: Int, extra: Int): Int = items.sumOf { it * scale } + extra
}

fun main() {
    println(g(listOf(1, 2)))
    println(h(listOf(1, 2)))
    println(k(listOf(1)))
    println(n(listOf(1, -1)))
    val b = Box(listOf(3, 4))
    println(b.total(2, 1))
    println(f(listOf(5, 6).sumOf { it.toDouble() }.toInt()))
}
