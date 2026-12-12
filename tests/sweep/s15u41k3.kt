// Inlined `sumOf` lambdas in property getters (expression bodies) and methods, Int and Long selectors,
// `it` used once and twice.
data class Item(val sku: String, val cents: Long, val qty: Int)

class Bundle(val parts: List<Item>) {
    val cents: Long get() = parts.sumOf { it.cents }
    val qty: Int get() = parts.sumOf { it.qty }
    val double: Long get() = parts.sumOf { it.cents + it.cents }
    val mixed: Long get() = parts.sumOf { it.qty.toLong() * it.cents }
}

fun total(parts: List<Item>): Long = parts.sumOf { it.cents }

fun totalTwice(parts: List<Item>): Long {
    return parts.sumOf { it.cents * 2 }
}

fun main() {
    val items = listOf(Item("a", 1L, 3), Item("b", 2L, 4))
    val b = Bundle(items)
    println(b.cents)
    println(b.qty)
    println(b.double)
    println(b.mixed)
    println(total(items))
    println(totalTwice(items))
}
