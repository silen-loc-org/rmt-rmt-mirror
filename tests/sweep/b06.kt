// Generic functions with several bounds: where clauses, Comparable, Number, and a clamp helper.
interface Priced {
    val price: Int
}

interface Labeled {
    val label: String
}

data class Item(override val label: String, override val price: Int, val qty: Int) : Priced, Labeled

data class Coupon(override val label: String, override val price: Int) : Priced, Labeled

fun <T> cheapest(items: List<T>): T? where T : Priced, T : Labeled =
    items.minByOrNull { it.price }

fun <T> describeBest(items: List<T>): String where T : Labeled, T : Priced {
    val best = items.maxByOrNull { it.price } ?: return "nothing"
    return "${best.label}@${best.price}"
}

fun <T : Comparable<T>> clamp(value: T, lo: T, hi: T): T = when {
    value < lo -> lo
    value > hi -> hi
    else -> value
}

fun <N> sumAsDouble(values: Iterable<N>): Double where N : Number {
    var total = 0.0
    for (v in values) total += v.toDouble()
    return total
}

fun <K, V : Comparable<V>> keyOfMax(map: Map<K, V>): K? {
    var bestKey: K? = null
    var bestVal: V? = null
    for ((k, v) in map) {
        if (bestVal == null || v > bestVal) {
            bestKey = k
            bestVal = v
        }
    }
    return bestKey
}

fun <T> pairUp(xs: List<T>): List<Pair<T, T>> where T : Comparable<T> {
    val sorted = xs.sorted()
    return sorted.zipWithNext().filterIndexed { i, _ -> i % 2 == 0 }
}

class Stats<T>(private val items: List<T>) where T : Number, T : Comparable<T> {
    fun range(): String {
        if (items.isEmpty()) return "empty"
        val lo = items.min()
        val hi = items.max()
        return "[$lo..$hi]"
    }
}

fun main() {
    val items = listOf(
        Item("pen", 3, 10),
        Item("book", 12, 2),
        Item("lamp", 30, 1)
    )
    println(cheapest(items)?.label)
    println(cheapest(listOf<Coupon>()) == null)
    println(describeBest(items))
    println(describeBest(listOf(Coupon("ten", 10), Coupon("fifty", 50))))
    println(describeBest(emptyList<Item>()))

    println(clamp(15, 0, 10))
    println(clamp("m", "a", "k"))
    println(clamp(2.5, 1.0, 3.0))

    println(sumAsDouble(listOf(1, 2, 3)))
    println(sumAsDouble(listOf(1.5f, 2.25f)))
    println(sumAsDouble(setOf(10L, 20L)))

    val scores = mapOf("ann" to 7, "ben" to 9, "cy" to 4)
    println(keyOfMax(scores))
    println(keyOfMax(emptyMap<String, Int>()))

    println(pairUp(listOf(5, 1, 4, 2, 3, 6)))
    println(pairUp(listOf("d", "a", "c", "b")))

    println(Stats(listOf(3, 8, 1)).range())
    println(Stats(listOf(2.5, -1.0)).range())
    println(Stats(emptyList<Long>()).range())
}
