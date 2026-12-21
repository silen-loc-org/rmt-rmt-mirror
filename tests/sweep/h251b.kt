@JvmInline
value class Sku(val code: String) {
    init {
        require(code.isNotBlank()) { "blank sku" }
    }
    val prefix: String get() = code.substringBefore('-')
}

@JvmInline
value class Qty(val n: Int) {
    operator fun plus(other: Qty): Qty = Qty(n + other.n)
    operator fun minus(other: Qty): Qty = Qty(n - other.n)
    fun isEmpty(): Boolean = n == 0
}

@JvmInline
value class Cents(val value: Long) {
    override fun toString(): String = "$${value / 100}.${(value % 100).toString().padStart(2, '0')}"
}

data class Item(val sku: Sku, val name: String, val unitPrice: Cents)

class Inventory {
    private val items = LinkedHashMap<Sku, Item>()
    private val stock = HashMap<Sku, Qty>()
    private val log = ArrayList<String>()

    fun register(item: Item) {
        items[item.sku] = item
        stock.putIfAbsent(item.sku, Qty(0))
    }

    fun receive(sku: Sku, qty: Qty) {
        val current = stock.getOrPut(sku) { Qty(0) }
        stock[sku] = current + qty
        log += "recv ${sku.code} +${qty.n}"
    }

    fun ship(sku: Sku, qty: Qty): Boolean {
        val current = stock[sku] ?: return false.also { log += "unknown ${sku.code}" }
        if (current.n < qty.n) {
            log += "short ${sku.code} have=${current.n} want=${qty.n}"
            return false
        }
        stock[sku] = current - qty
        log += "ship ${sku.code} -${qty.n}"
        return true
    }

    fun totalValue(): Cents {
        var sum = 0L
        for ((sku, qty) in stock) {
            val price = items[sku]?.unitPrice?.value ?: continue
            sum += price * qty.n
        }
        return Cents(sum)
    }

    fun outOfStock(): List<String> = stock.filterValues { it.isEmpty() }.keys.map { it.code }.sorted()

    fun byPrefix(): Map<String, Int> {
        val out = sortedMapOf<String, Int>()
        for (sku in items.keys) {
            out[sku.prefix] = (out[sku.prefix] ?: 0) + (stock[sku]?.n ?: 0)
        }
        return out
    }

    fun log(): List<String> = log
}

fun main() {
    val inv = Inventory()
    inv.register(Item(Sku("TOOL-hammer"), "Hammer", Cents(1299)))
    inv.register(Item(Sku("TOOL-saw"), "Saw", Cents(2450)))
    inv.register(Item(Sku("PAINT-red"), "Red paint", Cents(899)))
    inv.register(Item(Sku("PAINT-blue"), "Blue paint", Cents(905)))
    inv.receive(Sku("TOOL-hammer"), Qty(10))
    inv.receive(Sku("TOOL-saw"), Qty(3))
    inv.receive(Sku("PAINT-red"), Qty(7))
    inv.receive(Sku("PAINT-red"), Qty(2))
    println("ship hammer 4: ${inv.ship(Sku("TOOL-hammer"), Qty(4))}")
    println("ship saw 5: ${inv.ship(Sku("TOOL-saw"), Qty(5))}")
    println("ship blue 1: ${inv.ship(Sku("PAINT-blue"), Qty(1))}")
    println("ship saw 3: ${inv.ship(Sku("TOOL-saw"), Qty(3))}")
    println("value: ${inv.totalValue()}")
    println("empty: ${inv.outOfStock()}")
    println("prefixes: ${inv.byPrefix()}")
    inv.log().forEach { println("  $it") }

    val a = Qty(3)
    val b = Qty(4)
    println("sum=${(a + b).n} diff=${(a - b).n} empty=${(a - a).isEmpty()}")
    println(Cents(5) .toString())
    println(Cents(123456))
    println(Sku("A-1") == Sku("A-1"))
    println(Sku("A-1").prefix + "|" + Sku("nodash").prefix)
    try {
        Sku("  ")
    } catch (e: IllegalArgumentException) {
        println("caught: ${e.message}")
    }
    val values = listOf(Qty(1), Qty(5), Qty(2)).map { it.n }.reduce { acc, n -> acc * 10 + n }
    println(values)
}
