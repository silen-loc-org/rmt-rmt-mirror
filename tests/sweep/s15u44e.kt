// Array constructors with an `init` lambda (inlined, no `$lambda$N`), then non-inline lambdas numbered after them.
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
    val flags = BooleanArray(4) { it % 2 == 0 }
    println(flags.toList().countWhere { !it })
    println(listOf(1, 2, 3).countWhere { it > 1 })
}
