// Row 15u23: inlined `sumBy` (a lambda's `Int` result is an `int` local, read with no unboxing) and its neighbours.
fun main() {
    val xs = listOf(1, 2, 3, 4)
    println(xs.sumBy { it * 2 })
    println(xs.windowed(2) { it.sum() })
    println(xs.fold(0) { acc, x -> acc + x })
    println(xs.foldIndexed(0) { i, acc, x -> acc + i * x })
    println(xs.associateBy { it * 2 })
    println(xs.associateWith { it * 2 })
    println(xs.filterIndexed { i, x -> i > 0 && x > 1 })
    println(xs.count { it > 1 })
    println(xs.zip(xs) { p, q -> p + q })
    println(xs.zipWithNext { p, q -> p * q })
}
