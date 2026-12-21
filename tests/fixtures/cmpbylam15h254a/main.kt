val first: (List<Int>) -> Int = { w -> w.sortedWith(compareBy<Int> { it }).first() }

val top: (List<Int>) -> Int = { w -> w.sortedWith(compareByDescending<Int> { it }).first() }

fun main() {
    println(first(listOf(3, 1, 2)))
    println(top(listOf(3, 1, 2)))
}
