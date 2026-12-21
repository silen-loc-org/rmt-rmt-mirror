data class Item(val sku: String, val category: String, val qty: Int, val price: Double?)

enum class Priority(val weight: Int) {
    LOW(1), MEDIUM(5), HIGH(10);

    fun boosted(): Priority = if (ordinal == values().size - 1) this else values()[ordinal + 1]
}

class Inventory(items: List<Item>) {
    private val items = items.toMutableList()
    private val log = mutableListOf<String>()

    fun restock(sku: String, n: Int): Boolean {
        val idx = items.indexOfFirst { it.sku == sku }
        if (idx < 0) {
            log += "miss:$sku"
            return false
        }
        val old = items[idx]
        items[idx] = old.copy(qty = old.qty + n)
        log += "restock:$sku+$n"
        return true
    }

    fun totalValue(): Double = items.sumOf { (it.price ?: 0.0) * it.qty }

    fun byCategory(): Map<String, List<String>> =
        items.groupBy({ it.category }, { it.sku })

    fun cheapest(k: Int): List<Item> = items
        .filter { it.price != null }
        .sortedWith(compareBy<Item> { it.price }.thenByDescending { it.qty }.thenBy { it.sku })
        .take(k)

    fun history(): List<String> = log.toList()

    fun snapshot(): List<Item> = items.map { it.copy() }
}

fun main() {
    val inv = Inventory(
        listOf(
            Item("A1", "tools", 4, 2.5),
            Item("B2", "tools", 0, 10.0),
            Item("C3", "food", 12, 0.75),
            Item("D4", "food", 3, null),
            Item("E5", "toys", 7, 2.5),
        )
    )
    println(inv.restock("B2", 5))
    println(inv.restock("Z9", 1))
    println(inv.history())
    println("%.2f".format(inv.totalValue()))
    println(inv.byCategory())
    println(inv.cheapest(3).map { it.sku })
    val (inStock, outOfStock) = inv.snapshot().partition { it.qty > 0 }
    println(inStock.size to outOfStock.size)
    println(inv.snapshot().groupingBy { it.category }.eachCount().toSortedMap())
    println(inv.snapshot().mapNotNull { it.price }.windowed(2) { (a, b) -> b - a })
    println(inv.snapshot().chunked(2).map { chunk -> chunk.sumOf { it.qty } })
    println(inv.snapshot().associate { it.sku to it.qty }.filterValues { it > 3 }.keys)
    println(inv.snapshot().zip(1..5).map { (item, i) -> "$i${item.sku.last()}" })
    println(inv.snapshot().maxByOrNull { it.qty * (it.price ?: 1.0) }?.sku)
    println(inv.snapshot().fold(0) { acc, item -> acc + item.qty })
    println(inv.snapshot().runningFold(0) { acc, item -> acc + item.qty })
    println(inv.snapshot().distinctBy { it.price }.size)
    println(inv.snapshot().all { it.sku.length == 2 } to inv.snapshot().none { it.category == "x" })

    println(Priority.LOW.boosted())
    println(Priority.HIGH.boosted())
    println(Priority.values().sumOf { it.weight })
    println(Priority.valueOf("MEDIUM").compareTo(Priority.HIGH))
    println(Priority.entries.map { it.name.lowercase() })
    val ranked = inv.snapshot().sortedWith(compareByDescending<Item> { it.qty }.thenBy { it.category })
    println(ranked.map { "${it.sku}:${it.qty}" })
}
