// Value classes over Int passed to a generic `fun interface`, directly and through a generic function.
fun interface Predicate<T> {
    fun test(x: T): Boolean
}

fun interface Mapper<T, R> {
    fun map(x: T): R
}

@JvmInline
value class Price(val cents: Int)

@JvmInline
value class Id(val raw: Long)

fun <T> filterWith(items: List<T>, p: Predicate<T>): List<T> {
    val out = ArrayList<T>()
    for (item in items) if (p.test(item)) out.add(item)
    return out
}

fun <T, R> mapWith(items: List<T>, m: Mapper<T, R>): List<R> = items.map { m.map(it) }

fun main() {
    val prices = listOf(Price(250), Price(99), Price(1000))
    println(filterWith(prices) { it.cents >= 100 })
    println(filterWith(prices, Predicate<Price> { it.cents < 300 }))
    println(mapWith(prices, Mapper<Price, Int> { it.cents * 2 }))
    println(mapWith(prices) { it.cents + 1 })
    val ids = listOf(Id(1L), Id(20L), Id(300L))
    println(filterWith(ids) { it.raw > 5L })
    println(mapWith(ids, Mapper<Id, Long> { it.raw * 3 }))
    val direct = Mapper<Price, Int> { it.cents - 1 }
    println(direct.map(Price(4)))
}
