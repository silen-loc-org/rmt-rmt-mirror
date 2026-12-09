fun main() {
    val xs = listOf(3000000000L, 4000000000L)
    for (v in xs.map { it.toUInt() }) println(v)
    println(xs.map { it.toULong() }.sumOf { it.toLong() })
    println(listOf(1, 2, 3).sumOf { it.toULong() })
    println(listOf(1, 2, 3).first { it > 1 }.toUInt())
}
