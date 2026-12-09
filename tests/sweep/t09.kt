fun main() { val xs = listOf(1, 2, 3, 4, 5); println(xs.zipWithNext { a, b -> b - a }); println(xs.partition { it > 2 }); println(xs.associate { it to it * it }[3]) }
