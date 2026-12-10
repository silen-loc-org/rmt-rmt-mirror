// Inventory with maps: mapValues, filterKeys, getOrDefault, getValue, and nested maps built with getOrPut.
data class Stock(val sku: String, val warehouse: String)

class Inventory {
    private val levels = HashMap<Stock, Int>()
    private val log = mutableMapOf<String, MutableList<String>>()

    fun add(sku: String, wh: String, qty: Int) {
        val key = Stock(sku, wh)
        levels[key] = levels.getOrDefault(key, 0) + qty
        log.getOrPut(sku) { mutableListOf() }.add("+$qty@$wh")
    }

    fun take(sku: String, wh: String, qty: Int): Boolean {
        val key = Stock(sku, wh)
        val have = levels[key] ?: return false
        if (have < qty) {
            log.getOrPut(sku) { mutableListOf() }.add("!$qty@$wh")
            return false
        }
        levels[key] = have - qty
        log.getOrPut(sku) { mutableListOf() }.add("-$qty@$wh")
        return true
    }

    fun totals(): Map<String, Int> {
        val bySku = HashMap<String, Int>()
        for ((k, v) in levels) bySku.merge(k.sku, v, Int::plus)
        return bySku
    }

    fun warehouseView(wh: String): Map<String, Int> =
        levels.entries
            .filter { it.key.warehouse == wh }
            .associate { it.key.sku to it.value }

    fun history(sku: String): List<String> = log.getValue(sku)

    fun levelsFor(sku: String): Map<String, Int> =
        levels.filterKeys { it.sku == sku }.mapKeys { it.key.warehouse }
}

fun main() {
    val inv = Inventory()
    inv.add("bolt", "north", 40)
    inv.add("bolt", "south", 15)
    inv.add("nut", "north", 25)
    inv.add("bolt", "north", 5)
    inv.add("gear", "south", 3)

    println(inv.take("bolt", "north", 10))
    println(inv.take("gear", "south", 9))
    println(inv.take("cog", "north", 1))

    println(inv.totals().toSortedMap())
    println(inv.warehouseView("north").toSortedMap())
    println(inv.levelsFor("bolt").toSortedMap())
    println(inv.history("bolt"))
    println(inv.history("gear"))

    val totals = inv.totals()
    val low = totals.filterValues { it < 20 }.keys.sorted()
    println("low=$low")
    val scaled = totals.mapValues { (_, v) -> v * 2 }
    println(scaled.values.sorted())
    println(totals.getOrDefault("missing", -1))
    println(totals.getValue("nut"))

    val stock = mapOf("a" to 1, "b" to 2, "c" to 3)
    val picked = stock.filterKeys { it != "b" }
    println(picked)
    println(stock.mapValues { it.value.toDouble() / 2 })
    println(stock.entries.sumOf { it.value })

    val byFirst = mutableMapOf<Char, MutableMap<String, Int>>()
    for (s in listOf("apple", "avocado", "banana", "blueberry", "cherry")) {
        byFirst.getOrPut(s[0]) { mutableMapOf() }[s] = s.length
    }
    println(byFirst.mapValues { it.value.size }.toSortedMap())
    println(byFirst['b']?.keys?.sorted())
    println(byFirst.keys.map { it.uppercaseChar() })
}
