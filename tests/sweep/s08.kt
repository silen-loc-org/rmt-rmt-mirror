fun main() { val xs = listOf(1, 2, 3, 4); println(xs.filter { it % 2 == 0 }.map { it * it }.sum()) }
