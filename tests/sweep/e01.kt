// A small shop inventory: enum with bodies, data class, abstract and open classes, an extension
// property, Delegates.observable, LinkedHashMap, and a sorted map of totals.
import kotlin.properties.Delegates

enum class Category(val taxPercent: Int, val label: String) {
    FOOD(5, "food"),
    TOOLS(20, "tools") {
        override fun describe(): String = "heavy $label"
    },
    BOOKS(0, "books");

    open fun describe(): String = "$label at $taxPercent%"
}

data class Item(val sku: String, val name: String, val cents: Long, val category: Category)

abstract class Entry(val item: Item) {
    abstract fun total(): Long
    open fun summary(): String = "${item.sku} total=${total()}"
}

class Stock(item: Item, var count: Int) : Entry(item) {
    override fun total(): Long = item.cents * count
    override fun summary(): String = "stock " + super.summary() + " count=$count"
}

class Reserved(item: Item, val holds: Int) : Entry(item) {
    override fun total(): Long = item.cents * holds
}

interface Priced {
    val cents: Long
    val withTax: Long get() = cents + cents * 10 / 100
}

class Bundle(val parts: List<Item>) : Priced {
    override val cents: Long get() = parts.sumOf { it.cents }
}

val Item.isFood: Boolean get() = category == Category.FOOD

class Inventory {
    private val entries = LinkedHashMap<String, Entry>()
    val history: MutableList<String> = mutableListOf()
    var revision: Int by Delegates.observable(0) { _, old, new ->
        history.add("rev $old -> $new")
    }

    fun add(entry: Entry) {
        entries[entry.item.sku] = entry
        revision++
    }

    fun find(sku: String): Entry? = entries[sku]

    fun totals(): Map<Category, Long> {
        val out = sortedMapOf<Category, Long>()
        for (e in entries.values) {
            out[e.item.category] = (out[e.item.category] ?: 0L) + e.total()
        }
        return out
    }

    fun names(): List<String> = entries.values.filter { it.item.isFood }.map { it.item.name }
}

fun main() {
    val apple = Item("A1", "apple", 45, Category.FOOD)
    val hammer = Item("T9", "hammer", 1299, Category.TOOLS)
    val novel = Item("B3", "novel", 899, Category.BOOKS)
    val inv = Inventory()
    inv.add(Stock(apple, 12))
    inv.add(Reserved(hammer, 2))
    inv.add(Stock(novel, 3))
    println(inv.revision)
    println(inv.find("A1")?.summary())
    println(inv.find("T9")?.summary())
    println(inv.find("Z0")?.summary())
    println(inv.totals())
    println(inv.names())
    inv.history.forEach { println(it) }
    for (c in Category.entries) println("${c.name}: ${c.describe()} ord=${c.ordinal}")
    val bundle = Bundle(listOf(apple, novel))
    println("bundle ${bundle.cents} tax ${bundle.withTax}")
    val copy = hammer.copy(cents = 1000)
    val (sku, name, cents, cat) = copy
    println("$sku $name $cents $cat ${copy == hammer} ${cat.describe()}")
    val counted = inv.find("A1") as Stock
    counted.count -= 5
    println(counted.summary())
    println(inv.totals()[Category.FOOD])
    println(Category.TOOLS.label.uppercase())
    println(apple.isFood to hammer.isFood)
}
