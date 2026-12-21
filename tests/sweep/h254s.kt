data class Item(val sku: String, val category: String, val price: Int, val qty: Int, val tags: List<String>)

data class Order(val id: Int, val lines: List<Pair<String, Int>>, val priority: Boolean)

class OutOfStock(val sku: String, val wanted: Int, val have: Int) :
    Exception("out of stock: $sku wanted=$wanted have=$have")

class Inventory(items: List<Item>) {
    private val stock = LinkedHashMap<String, Item>()

    init {
        for (it in items) stock[it.sku] = it
    }

    fun reserve(order: Order): Result<Int> = runCatching {
        var total = 0
        for ((sku, n) in order.lines) {
            val item = stock[sku] ?: error("unknown sku $sku")
            if (item.qty < n) throw OutOfStock(sku, n, item.qty)
            total += item.price * n
        }
        for ((sku, n) in order.lines) {
            stock[sku] = stock.getValue(sku).let { it.copy(qty = it.qty - n) }
        }
        total
    }

    fun snapshot(): List<Item> = stock.values.toList()
}

fun <K, V : Comparable<V>> Map<K, List<V>>.maxByKey(): Map<K, V?> =
    mapValues { (_, vs) -> vs.maxOrNull() }

fun summarizeByCategory(items: List<Item>): Map<String, Triple<Int, Int, String>> {
    val grouped = items.groupBy { it.category }
    return grouped.mapValues { (_, group) ->
        val value = group.sumOf { it.price * it.qty }
        val count = group.sumOf { it.qty }
        val priciest = group.sortedWith(compareByDescending<Item> { it.price }.thenBy { it.sku }).first().sku
        Triple(value, count, priciest)
    }
}

fun tagIndex(items: List<Item>): Map<String, List<String>> {
    val out = sortedMapOf<String, MutableList<String>>()
    for (item in items) {
        for (t in item.tags) out.getOrPut(t) { mutableListOf() }.add(item.sku)
    }
    return out
}

fun main() {
    val items = listOf(
        Item("A-1", "tools", 1250, 4, listOf("metal", "hand")),
        Item("B-2", "tools", 399, 20, listOf("plastic")),
        Item("C-3", "garden", 2199, 2, listOf("metal", "outdoor")),
        Item("D-4", "garden", 899, 0, listOf("outdoor")),
        Item("E-5", "office", 150, 50, emptyList()),
    )
    val inv = Inventory(items)
    val orders = listOf(
        Order(1, listOf("A-1" to 2, "E-5" to 10), false),
        Order(2, listOf("C-3" to 3), true),
        Order(3, listOf("D-4" to 1), false),
        Order(4, listOf("Z-9" to 1), false),
        Order(5, listOf("C-3" to 2, "B-2" to 5), true),
        Order(6, emptyList(), false),
    )
    val outcomes = orders.map { o -> o.id to inv.reserve(o) }
    for ((id, r) in outcomes) {
        val msg = r.fold(onSuccess = { "total=$it" }, onFailure = { e -> "failed(${e::class.simpleName}): ${e.message}" })
        println("order $id $msg")
    }
    val revenue = outcomes.sumOf { (_, r) -> r.getOrDefault(0) }
    println("revenue=$revenue")
    println(inv.snapshot().map { "${it.sku}:${it.qty}" })

    println(summarizeByCategory(inv.snapshot()).toSortedMap())
    println(tagIndex(items))

    val tagsMax = tagIndex(items).maxByKey()
    println(tagsMax)
    val pricesByCat = items.groupBy({ it.category }, { it.price })
    println(pricesByCat.maxByKey())

    val priority = orders.filter { it.priority }.flatMap { o -> o.lines.map { it.first } }.distinct()
    println(priority)
    val biggestLine = orders.flatMap { it.lines }.maxByOrNull { (sku, n) -> n * (items.firstOrNull { it.sku == sku }?.price ?: 0) }
    println(biggestLine)
    val ranked = items.sortedWith(
        compareBy<Item> { it.category }.thenByDescending { it.tags.size }.thenBy { it.sku }
    ).map { it.sku }
    println(ranked)
    println(items.partition { it.qty == 0 }.let { (out, _) -> out.map { it.sku } })
    println(items.fold(0L) { acc, it -> acc + it.price.toLong() * it.qty })
}
