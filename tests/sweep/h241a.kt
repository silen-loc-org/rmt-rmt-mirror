const val MAX_STOCK = 100
const val CURRENCY = "EUR"

var auditCount = 0

val defaultTags = listOf("new", "sale")

data class Item(val sku: String, val name: String, val price: Int, val qty: Int = 0) {
    val total: Int
        get() = price * qty
}

class Inventory {
    private val items = mutableMapOf<String, Item>()
    private val log = mutableListOf<String>()

    companion object {
        const val VERSION = 3

        fun create(vararg seed: Item): Inventory {
            val inv = Inventory()
            for (item in seed) inv.add(item)
            return inv
        }
    }

    fun add(item: Item): Boolean {
        auditCount++
        val existing = items[item.sku]
        if (existing != null) {
            val merged = existing.copy(qty = minOf(existing.qty + item.qty, MAX_STOCK))
            items[item.sku] = merged
            log += "merge ${item.sku} -> ${merged.qty}"
            return false
        }
        items[item.sku] = item.copy(qty = minOf(item.qty, MAX_STOCK))
        log += "add ${item.sku}"
        return true
    }

    fun remove(sku: String, count: Int): Int {
        val item = items[sku] ?: return 0
        val taken = minOf(count, item.qty)
        items[sku] = item.copy(qty = item.qty - taken)
        log += "remove $sku x$taken"
        return taken
    }

    fun value(): Int = items.values.sumOf { it.total }

    fun report(): String = buildString {
        append("v$VERSION ")
        for ((sku, item) in items.toSortedMap()) {
            val (_, name, price, qty) = item
            append("$sku:$name@$price*$qty ")
        }
        append("[$CURRENCY]")
    }

    fun history(): List<String> = log.toList()
}

fun main() {
    val inv = Inventory.create(
        Item("A1", "bolt", 2, 10),
        Item("B2", "nut", 1, 50),
        Item("C3", "gear", 15, 4)
    )
    inv.add(Item("A1", "bolt", 2, 5))
    println("new D4: " + inv.add(Item("D4", "spring", 3, 200)))
    println("removed: " + inv.remove("B2", 20))
    println("removed: " + inv.remove("Z9", 1))
    println("value=${inv.value()}")
    println(inv.report())
    inv.history().forEachIndexed { i, s -> println("$i: $s") }
    println("audit=$auditCount tags=$defaultTags")
    val first = Item("E5", "cog", 7)
    println(first)
    println(first == first.copy())
    println(first.copy(price = 9).total)
}
