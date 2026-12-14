// Row 15u37i9a: a `sumOf` whose receiver is an inline call (`filterIsInstance`, `map`, `filter`) takes the
// first free slot after it, as in kotlinc; the `groupingBy` chain after it runs.
data class Item(val kind: String, val n: Int)

fun total(xs: List<Any>): Int = xs.filterIsInstance<String>().sumOf { it.length }

fun lengths(xs: List<String>): Int = xs.map { it.length }.sumOf { it }

fun main() {
    val xs: List<Any> = listOf("ab", 1, "cde")
    println(total(xs))
    println(lengths(listOf("a", "bb")))
    val items = listOf(Item("a", 1), Item("b", 2), Item("a", 3))
    val counts = items.groupingBy { it.kind }.eachCount()
    println(counts["a"])
    println(items.filter { it.n > 1 }.sumOf { it.n })
}
