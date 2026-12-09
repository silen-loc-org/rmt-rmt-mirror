fun main() { val xs = listOf(1, 2, 3); println(xs.maxOf { it.toDouble() }); println(listOf(1.0, 2.5).maxOf { it }); println(listOf(1.0, 2.5).minOf { it }); println(xs.sumOf { it.toLong() * 2 }) }
