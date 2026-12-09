fun wide(a: Long, d: Double, n: Int) {
    println(a * 2L)
    println(d / 3)
    println(n.toDouble() / 3)
    println(n.toLong() * a)
    println(listOf(1, 2).sumOf { it.toLong() })
    println(listOf(1L).first())
    println(listOf(d).first())
    println(if (n > 2) a else 2L)
    println(a.coerceAtLeast(2L))
    println(a + n)
    println(runCatching { 5 }.getOrNull())
    println(runCatching { 5L }.getOrNull())
    println(listOf(1L, 2L).sumOf { it })
    println(mapOf(1 to 2L).getValue(1))
}

fun main() {
    wide(3L, 2.5, 4)
    println(runCatching { "x" }.getOrNull())
}
