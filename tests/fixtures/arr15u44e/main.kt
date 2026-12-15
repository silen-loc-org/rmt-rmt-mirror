fun <T> Iterable<T>.countWhere(pred: (T) -> Boolean): Int {
    var n = 0
    for (x in this) if (pred(x)) n++
    return n
}

fun main() {
    val sizes = IntArray(3) { it * it }
    println(sizes.toList().countWhere { it > 0 })
    val names = Array(2) { "s$it" }
    println(names.toList().countWhere { it.length > 1 })
    println(listOf(1).countWhere { it > 1 })
}
