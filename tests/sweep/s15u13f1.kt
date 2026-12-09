fun main() {
    val xs = listOf(1, 2, 3)
    println(xs.sumOf { it.toULong() })
    println(xs.sumOf { it.toLong() })
}
