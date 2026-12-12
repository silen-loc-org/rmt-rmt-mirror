// `MutableMap.set` (`m[k] = v`) over value classes of the module: a `Sku` key and a `Qty` value in a
// class property, a `String`-keyed map of `Sku` values, a `Stamp` key (`Long`), and the values read back.
@JvmInline
value class Sku(val code: String)

@JvmInline
value class Qty(val n: Int)

@JvmInline
value class Stamp(val at: Long)

class Ledger {
    private val bins = LinkedHashMap<Sku, Qty>()

    fun put(sku: Sku, qty: Qty) {
        bins[sku] = qty
    }

    fun total(): Int {
        var sum = 0
        for (q in bins.values) sum += q.n
        return sum
    }
}

fun main() {
    val l = Ledger()
    l.put(Sku("apple"), Qty(3))
    l.put(Sku("pear"), Qty(4))
    l.put(Sku("apple"), Qty(5))
    println(l.total())
    val byName = LinkedHashMap<String, Sku>()
    byName["a"] = Sku("alpha")
    byName["b"] = Sku("beta")
    println(byName.size)
    println(byName.keys)
    val stamps = LinkedHashMap<Stamp, Sku>()
    stamps[Stamp(5L)] = Sku("late")
    println(stamps.size)
}
