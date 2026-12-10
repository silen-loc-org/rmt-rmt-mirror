// `fun interface` SAM conversions with generic parameters, passed to generic code.
fun interface Predicate<T> {
    fun test(x: T): Boolean
}

fun interface Reducer<A, T> {
    fun reduce(acc: A, x: T): A
}

fun interface Formatter<T> {
    fun format(x: T): String
}

@JvmInline
value class Price(val cents: Int)

fun <T> filterWith(items: List<T>, p: Predicate<T>): List<T> {
    val out = ArrayList<T>()
    for (item in items) if (p.test(item)) out.add(item)
    return out
}

fun <A, T> fold2(items: List<T>, init: A, r: Reducer<A, T>): A {
    var acc = init
    for (x in items) acc = r.reduce(acc, x)
    return acc
}

fun <T> render(items: List<T>, f: Formatter<T>): String = items.joinToString(", ", "<", ">") { f.format(it) }

fun <T> both(p: Predicate<T>, q: Predicate<T>): Predicate<T> = Predicate { x -> p.test(x) && q.test(x) }

fun <T> negate(p: Predicate<T>): Predicate<T> = Predicate<T> { !p.test(it) }

class Registry<T> {
    private val handlers = ArrayList<Formatter<T>>()
    fun add(f: Formatter<T>) {
        handlers.add(f)
    }
    fun run(x: T): List<String> = handlers.map { it.format(x) }
}

fun main() {
    val nums = listOf(3, 8, 12, 5, 20)
    println(filterWith(nums) { it > 4 })
    println(filterWith(nums, Predicate<Int> { it % 2 == 0 }))
    val evenBig = both(Predicate<Int> { it > 5 }, Predicate<Int> { it % 2 == 0 })
    println(filterWith(nums, evenBig))
    println(filterWith(nums, negate(evenBig)))

    val prices = listOf(Price(250), Price(99), Price(1000))
    println(filterWith(prices) { it.cents >= 100 })
    println(prices)
    val cheap = Predicate<Price> { it.cents < 300 }
    println(filterWith(prices, cheap))
    println(filterWith(prices, negate(cheap)).map { it.cents })

    println(fold2(nums, 0) { acc, x -> acc + x })
    println(fold2(nums, 1L) { acc, x -> acc * x })
    println(fold2(prices, "") { acc, p -> acc + p.cents + ";" })
    println(fold2(listOf('a', 'b'), StringBuilder()) { sb, c -> sb.append(c.uppercaseChar()) }.toString())
    println(fold2(listOf(true, false, true), 0) { acc, b -> if (b) acc + 1 else acc })
    println(fold2(listOf<Int?>(1, null, 3), 0) { acc, x -> acc + (x ?: 10) })

    println(render(nums) { "n$it" })
    println(render(prices) { "$${it.cents / 100}.${(it.cents % 100).toString().padStart(2, '0')}" })
    println(render(listOf<Any?>(null, 'x', 2.5)) { it.toString() })
    println(render(listOf(Pair(1, 'a'))) { (n, c) -> "$c$n" })

    val reg = Registry<Price>()
    reg.add(Formatter { "cents=${it.cents}" })
    reg.add { "eur=${it.cents / 100.0}" }
    println(reg.run(Price(150)))
    val regInts = Registry<Int>()
    regInts.add(Formatter { it.toString().reversed() })
    println(regInts.run(120))
    val fromLambda: Formatter<Long> = Formatter { v -> "L$v" }
    println(fromLambda.format(7L))
    val pred: Predicate<String?> = Predicate { it == null || it.isEmpty() }
    println(listOf<String?>(null, "", "x").filter { pred.test(it) })
    val anyPred: Predicate<Any> = Predicate { it is Price }
    println(filterWith(listOf<Any>(Price(1), "p", 2)) { anyPred.test(it) })
    println(anyPred.test(Price(9)))
}
