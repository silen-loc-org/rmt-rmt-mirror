fun interface Predicate<T> {
    fun test(x: T): Boolean
}

fun <T> filterWith(items: List<T>, p: Predicate<T>): List<T> {
    val out = ArrayList<T>()
    for (item in items) if (p.test(item)) out.add(item)
    return out
}

@JvmInline
value class Price(val cents: Int)

fun main() {
    val prices = listOf(Price(250), Price(99), Price(1000))
    println(filterWith(prices) { it.cents >= 100 })
}
