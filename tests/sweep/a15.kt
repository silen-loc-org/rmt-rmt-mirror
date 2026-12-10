// A small inventory: data classes, sorting with comparators, map updates, and error reporting.
data class Item(val sku: String, val qty: Int, val unitCents: Long)

class OutOfStock(val sku: String, val wanted: Int) : Exception("out of stock: $sku x$wanted")

class Inventory {
    private val items = LinkedHashMap<String, Item>()

    fun put(item: Item) {
        items[item.sku] = item
    }

    fun take(sku: String, n: Int): Item {
        val current = items[sku] ?: throw NoSuchElementException("no sku $sku")
        if (current.qty < n) throw OutOfStock(sku, n)
        val updated = current.copy(qty = current.qty - n)
        items[sku] = updated
        return updated
    }

    fun value(): Long = items.values.sumOf { it.qty * it.unitCents }

    fun report(order: Comparator<Item>): List<String> =
        items.values.sortedWith(order).map { "${it.sku}=${it.qty}" }
}

fun cents(c: Long): String = "%d.%02d".format(c / 100, c % 100)

fun main() {
    val inv = Inventory()
    inv.put(Item("nut", 40, 15))
    inv.put(Item("bolt", 12, 120))
    inv.put(Item("gear", 3, 1999))
    println(cents(inv.value()))
    println(inv.report(compareBy<Item> { it.sku }))
    println(inv.report(compareByDescending<Item> { it.qty }.thenBy { it.sku }))
    val left = inv.take("bolt", 5)
    println(left)
    val tries = listOf("gear" to 2, "gear" to 2, "cog" to 1, "nut" to 10)
    for ((sku, n) in tries) {
        try {
            val got = inv.take(sku, n)
            println("took $n of ${got.sku}, now ${got.qty}")
        } catch (e: OutOfStock) {
            println("refused: ${e.message}")
        } catch (e: NoSuchElementException) {
            println("missing: ${e.message}")
        }
    }
    println(cents(inv.value()))
    val byPrice = inv.report(Comparator<Item> { a, b -> b.unitCents.compareTo(a.unitCents) })
    println(byPrice)
    val (sku, qty, price) = left
    println("$sku $qty $price")
    println(left.copy() == left && left !== left.copy())
    println(listOf(1, 2).hashCode() == listOf(1, 2).hashCode())
}
