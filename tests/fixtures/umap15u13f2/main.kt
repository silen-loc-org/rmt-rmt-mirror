fun main() {
    val xs = listOf(3000000000L, 4000000000L)
    println(xs.map { it.toUInt() })
    println(xs.map { it.toULong() })
    println(listOf(1, 2, 3).map { it.toUInt() })
    println(listOf(1, 2, 3).sumOf { it.toUInt() })
}
