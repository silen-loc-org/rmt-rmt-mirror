// `MutableMap.set` (`m[k] = v`, an inline library call) over a value class of the module, as the key
// (`String`), as the value (`Int`), and as both (`Long` key): kotlinc boxes the key and the value
// at the `Map.put` call (row 15u39e10i, lowered shape `set`; derived from kotlinc output).
@JvmInline
value class Sku(val code: String)

@JvmInline
value class Qty(val n: Int)

@JvmInline
value class Stamp(val at: Long)

class Warehouse(val name: String) {
    private val bins = LinkedHashMap<Sku, Qty>()

    fun put(sku: Sku, qty: Qty) {
        bins[sku] = qty
    }

    fun size(): Int = bins.size
}

fun main() {
    val w = Warehouse("north")
    w.put(Sku("apple"), Qty(3))
    w.put(Sku("pear"), Qty(0))
    println(w.size())
    val m = LinkedHashMap<Sku, String>()
    m[Sku("x")] = "v"
    println(m.size)
    val byQty = LinkedHashMap<String, Qty>()
    byQty["k"] = Qty(7)
    println(byQty)
    val stamps = LinkedHashMap<Stamp, Sku>()
    stamps[Stamp(5L)] = Sku("late")
    println(stamps.size)
}
