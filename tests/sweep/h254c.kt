enum class Level { LOW, MID, HIGH }

inline fun <reified T> List<Any?>.filterType(): List<T> {
    val out = ArrayList<T>()
    for (x in this) if (x is T) out.add(x)
    return out
}

inline fun <reified T> typeTag(v: Any?): String =
    if (v is T) "${T::class.simpleName}" else "no"

inline fun <reified E : Enum<E>> enumNames(): List<String> = enumValues<E>().map { it.name }

inline fun <T> firstNonNull(limit: Int, crossinline onStep: (Int) -> Unit, body: (Int) -> T?): T? {
    for (i in 0 until limit) {
        onStep(i)
        val r = body(i)
        if (r != null) return r
    }
    return null
}

inline fun <T, R> Iterable<T>.mapTracked(noinline label: ((T) -> String)?, transform: (T) -> R): List<R> {
    val out = ArrayList<R>()
    for (x in this) {
        val l = label?.invoke(x)
        if (l != null) println("track $l")
        out.add(transform(x))
    }
    return out
}

inline fun withRetries(times: Int, action: (attempt: Int) -> Boolean): Int {
    var attempts = 0
    run loop@{
        repeat(times) { i ->
            attempts = i + 1
            if (action(i)) return@loop
        }
    }
    return attempts
}

inline fun runAll(items: List<String>, crossinline sink: (String) -> Unit): () -> Unit = {
    items.forEach { sink(it) }
}

inline fun <T> measure(name: String, block: () -> T): T {
    val r = block()
    println("measured $name")
    return r
}

class Box<T>(val value: T) {
    inline fun <R> map(f: (T) -> R): Box<R> = Box(f(value))
    inline fun peek(f: (T) -> Unit): Box<T> {
        f(value)
        return this
    }
}

fun main() {
    val mixed: List<Any?> = listOf(1, "two", 3.0, null, "five", 6, Level.MID, 'c', "seven")
    println(mixed.filterType<String>())
    println(mixed.filterType<Int>().sum())
    println(mixed.filterType<Level>())
    println(mixed.filterType<Number>().map { it.toDouble() })

    println(typeTag<Int>(5) + " " + typeTag<Int>("x") + " " + typeTag<CharSequence>("abc"))
    println(enumNames<Level>())

    val seen = mutableListOf<Int>()
    val found = firstNonNull(10, { seen += it }) { i ->
        if (i * i > 20) "found at $i" else null
    }
    println("$found seen=$seen")

    var labelCalls = 0
    val labeler: ((Int) -> String)? = { "n$it" }
    val mapped = listOf(4, 5, 6).mapTracked(labeler) { it * it }
    val unlabeled = listOf(7, 8).mapTracked(null) { it + 1 }
    labelCalls += mapped.size + unlabeled.size
    println("mapped=$mapped unlabeled=$unlabeled calls=$labelCalls")

    val tries = withRetries(6) { i -> i == 3 }
    val tries2 = withRetries(2) { false }
    println("tries=$tries tries2=$tries2")

    val log = StringBuilder()
    val run = runAll(listOf("x", "y", "z")) { log.append(it).append('|') }
    run()
    run()
    println(log)

    val m = measure("sum") { (1..10).sum() }
    println("m=$m")

    val chained = Box(3).map { it * 2 }.peek { println("peek $it") }.map { "v=$it" }
    println(chained.value)

    val total = listOf(1, 2, 3).fold(0) { acc, x ->
        val boxed = Box(acc + x).map { it * 10 }
        boxed.value / 10
    }
    println("total=$total")
}
