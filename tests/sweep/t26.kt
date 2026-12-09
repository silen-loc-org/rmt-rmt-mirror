fun main() { val xs = listOf(3, 1, 2); println(xs.sortedWith(compareByDescending { it })); println(xs.minOf { it * 2 }); println(xs.withIndex().map { (i, v) -> i * v }) }
