fun main() { val xs = listOf(5, 8, 13); println(xs.first { it > 6 }); println(xs.firstOrNull { it > 100 }); println(xs.last()); println(xs.sumOf { it.toLong() }) }
