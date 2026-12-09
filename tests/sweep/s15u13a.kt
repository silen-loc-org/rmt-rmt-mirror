fun main() { val xs = listOf(1, 2, 3); println(xs.sumOf { it.toLong() }); println(xs.sumOf { it.toDouble() }); println(xs.sumOf { 1.5 }); println(listOf(1.0, 2.5).sumOf { it * 2.0 }) }
