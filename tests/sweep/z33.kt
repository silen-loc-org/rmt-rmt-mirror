// compareTo across primitive types (Long vs Int, Double vs Float), coerceIn / coerceAtLeast / coerceAtMost on each kind,
// Comparator lambdas, minOrNull on Long, and NaN ordering.
fun clampAll(xs: List<Int>, lo: Int, hi: Int): List<Int> = xs.map { it.coerceIn(lo, hi) }

fun main() {
    println(clampAll(listOf(-5, 3, 99), 0, 10))
    println(15L.coerceIn(1L, 10L))
    println(2.5.coerceIn(0.0, 1.0))
    println('k'.coerceIn('a', 'f'))
    println(3.coerceAtLeast(7) - 10.coerceAtMost(4))
    println((-1).coerceAtLeast(0))
    println(1.5f.coerceAtLeast(2f))
    println(5L.compareTo(3))
    println(3.compareTo(5L))
    println(2.0.compareTo(2.0f))
    println("b".compareTo("a"))
    println(compareValues(4, 9))
    println(maxOf(3L, 8))
    println(minOf(2.5, 1.5))
    println(listOf(3L, -1L).minOrNull() ?: 0L)
    val cmp = Comparator<Int> { a, b -> b.compareTo(a) }
    println(listOf(1, 5, 3).sortedWith(cmp))
    println(10.compareTo(10) == 0)
    println(1.0 < Double.NaN)
    println(Int.MAX_VALUE.coerceAtLeast(Int.MIN_VALUE))
    println(5.coerceIn(7, 9))
    println(1 < 2L)
    println(0.1f.compareTo(0.1))
    println(listOf(2.0, Double.NaN, -1.0).sorted())
}
