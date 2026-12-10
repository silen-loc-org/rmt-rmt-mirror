// Stock keeping units as a value class in collections, maps, pairs and vararg calls.
@JvmInline
value class Sku(val code: String)

@JvmInline
value class Qty(val n: Int)

fun <T> onlyOne(items: List<T>): T? = if (items.size == 1) items[0] else null

fun joinSkus(skus: List<Sku>): String = skus.joinToString("+") { it.code }

fun <K, V> invert(m: Map<K, V>): Map<V, K> {
    val out = LinkedHashMap<V, K>()
    for ((k, v) in m) out[v] = k
    return out
}

fun <T> firstMatching(items: Iterable<T>, pred: (T) -> Boolean): T? {
    for (item in items) if (pred(item)) return item
    return null
}

class Warehouse(val name: String) {
    private val bins = LinkedHashMap<Sku, Qty>()

    fun put(sku: Sku, qty: Qty) {
        bins[sku] = qty
    }

    fun take(sku: Sku, count: Int): Qty? {
        val have = bins[sku] ?: return null
        if (have.n < count) return null
        val left = Qty(have.n - count)
        bins[sku] = left
        return left
    }

    fun snapshot(): List<Pair<Sku, Qty>> = bins.entries.map { Pair(it.key, it.value) }
}

fun main() {
    val a = Sku("apple")
    val b = Sku("pear")
    println(a)
    println(listOf(a, b))
    println(Pair(a, Qty(3)))
    println(Pair(a, Qty(3)).first.code.length)
    val stock = linkedMapOf(a to Qty(4), b to Qty(0))
    println(stock)
    println(stock[a])
    println(stock.getValue(b).n)
    println(stock.keys.map { it.code.uppercase() })
    println(invert(mapOf("x" to a, "y" to b)))
    println(joinSkus(listOf(a, b, Sku("fig"))))
    println(joinSkus(emptyList()))
    val single = onlyOne(listOf(b))
    println(single)
    println(onlyOne(listOf(a, b)))
    println(onlyOne(emptyList<Sku>()))
    val maybe: Sku? = if (a.code.length > 3) a else null
    println(maybe)
    println("sku=$maybe qty=${stock[a]}")
    println(maybe?.code ?: "none")
    val names = listOf<Any>(a, Qty(2), "raw", 7)
    println(names)
    println(names.filterIsInstance<Sku>())
    println(a == Sku("apple"))
    println(a.hashCode() == Sku("apple").hashCode())
    val grouped = listOf(a, b, Sku("apple")).groupBy { it.code.length }
    println(grouped)
    val sorted = listOf(Sku("pear"), Sku("apple"), Sku("fig")).sortedBy { it.code }
    println(sorted)
    println(sorted.map { Qty(it.code.length) })
    println(sorted.zip(listOf(Qty(1), Qty(2), Qty(3))))
    val set = setOf(a, Sku("apple"), b)
    println(set.size)
    println(set)
    println("stock: ${stock.entries.first()}")
    println(Triple(a, b, Qty(9)))
    println(Pair<Sku?, Qty?>(null, Qty(1)))
    println(firstMatching(sorted) { it.code.startsWith("p") })
    println(firstMatching(sorted) { it.code.startsWith("z") })

    val w = Warehouse("north")
    w.put(a, Qty(10))
    w.put(b, Qty(2))
    println(w.take(a, 4))
    println(w.take(b, 5))
    println(w.take(Sku("kiwi"), 1))
    println(w.snapshot())
    println(w.snapshot().map { it.first })
    println(w.snapshot().associate { it.first.code to it.second.n })
}
