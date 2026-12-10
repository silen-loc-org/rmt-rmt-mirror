// The program's own inline higher-order functions with crossinline and noinline parameters.
inline fun repeatUntil(limit: Int, crossinline body: (Int) -> Boolean): Int {
    var i = 0
    while (i < limit) {
        val go = body(i)
        if (!go) break
        i++
    }
    return i
}

inline fun <T> measureAll(items: List<T>, noinline tag: (T) -> String, action: (T) -> Unit): List<String> {
    val out = ArrayList<String>()
    for (item in items) {
        action(item)
        out.add(tag(item))
    }
    return out
}

inline fun <T, R> mapTwice(x: T, crossinline f: (T) -> R, g: (R) -> R): R = g(f(x))

inline fun runDeferred(crossinline block: () -> String): () -> String = { "deferred:" + block() }

class Counter {
    var hits = 0
    fun bump(): Int {
        hits++
        return hits
    }
}

fun applyTwice(f: (Int) -> Int, x: Int): Int = f(f(x))

fun main() {
    val seen = ArrayList<Int>()
    val stopped = repeatUntil(10) { i ->
        seen.add(i * i)
        i < 4
    }
    println(stopped)
    println(seen)

    val counter = Counter()
    val c2 = repeatUntil(3) { counter.bump() > 0 }
    println("$c2 ${counter.hits}")

    val names = listOf(Pair("a", 1), Pair("bb", 2))
    val tags = measureAll(names, { p -> "${p.first}#${p.second}" }) { p -> counter.bump() }
    println(tags)
    println(counter.hits)

    val total = mapTwice(3, { it * 10 }, { it + 1 })
    println(total)
    println(mapTwice("go", { it.uppercase() }, { it + "!" }))
    println(mapTwice(2.5, { it.toInt() }, { it * it }))

    val deferred = runDeferred { "x=" + listOf(1, 2).sum() }
    println(deferred())
    println(deferred())

    val step: (Int) -> Int = { it + 3 }
    println(applyTwice(step, 1))
    println(applyTwice({ it * it }, 3))
    val tagged = measureAll(listOf('x', 'y'), { c -> c.uppercaseChar().toString() }) { c -> println("visit $c") }
    println(tagged)
    val longs = measureAll(listOf(10L, 20L), { v -> "long:$v" }) { }
    println(longs)
    val opt: Int? = repeatUntil(2) { true }.takeIf { it > 1 }
    println(opt)
    val trailing = mapTwice(listOf(1, 2), { it.map { x -> x * 2 } }) { it.reversed() }
    println(trailing)
    val boolRes = mapTwice(false, { !it }, { it || false })
    println(boolRes)
    println(mapTwice(7L, { it.toString() }, { "$it;" }))
}
