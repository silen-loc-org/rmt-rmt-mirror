@JvmInline value class Sku(val code: String)

@JvmInline value class Qty(val n: Int)

fun <T> onlyOne(items: List<T>): T? = if (items.size == 1) items[0] else null

fun main() {
    val snap: List<Pair<Sku, Qty>> = listOf(Pair(Sku("a"), Qty(1)), Pair(Sku("b"), Qty(2)))
    println(snap.associate { it.first.code to it.second.n })
    println(snap.associate { it.first to it.second })
    val b = Sku("pear")
    val single = onlyOne(listOf(b))
    println(single)
    println(onlyOne(listOf(b)))
}
