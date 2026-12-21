import kotlin.reflect.KClass

fun <T : Comparable<T>> maxOf3(a: T, b: T, c: T): T {
    var best = a
    if (b > best) best = b
    if (c > best) best = c
    return best
}

inline fun <reified T> filterType(items: List<Any?>): List<T> {
    val out = ArrayList<T>()
    for (x in items) {
        if (x is T) out.add(x)
    }
    return out
}

inline fun <reified T : Any> typeName(): String = T::class.simpleName ?: "?"

interface Source<out T> {
    fun next(): T?
}

class Countdown(private var n: Int) : Source<Int> {
    override fun next(): Int? = if (n <= 0) null else n--
}

class Words(private val parts: List<String>) : Source<String> {
    private var i = 0
    override fun next(): String? = if (i < parts.size) parts[i++] else null
}

fun <T> drain(src: Source<T>): List<T> {
    val out = mutableListOf<T>()
    while (true) {
        val v = src.next() ?: break
        out.add(v)
    }
    return out
}

interface Sink<in T> {
    fun accept(v: T)
    fun total(): Int
}

class Counter : Sink<CharSequence> {
    private var sum = 0
    override fun accept(v: CharSequence) {
        sum += v.length
    }
    override fun total(): Int = sum
}

fun feed(sink: Sink<String>, items: List<String>) {
    for (s in items) sink.accept(s)
}

class Box<T>(val value: T) {
    fun <R> map(f: (T) -> R): Box<R> = Box(f(value))
    override fun toString(): String = "Box($value)"
}

fun <K, V : Comparable<V>> maxByValue(m: Map<K, V>): Pair<K, V>? {
    var best: Pair<K, V>? = null
    for ((k, v) in m) {
        val cur = best
        if (cur == null || v > cur.second) best = k to v
    }
    return best
}

class Registry {
    private val entries = LinkedHashMap<KClass<*>, String>()
    fun <T : Any> register(cls: KClass<T>, label: String) {
        entries[cls] = label
    }
    fun labelOf(x: Any): String = entries.entries.firstOrNull { it.key.isInstance(x) }?.value ?: "none"
}

fun main() {
    println(maxOf3(3, 9, 4))
    println(maxOf3("pear", "apple", "zebra"))
    println(maxOf3(2.5, -1.0, 2.25))

    val mixed: List<Any?> = listOf(1, "two", 3L, null, "five", 6, 'c', 7.5)
    println(filterType<String>(mixed))
    println(filterType<Int>(mixed))
    println(filterType<Number>(mixed).map { it.toDouble() })
    println(typeName<String>() + " " + typeName<List<Int>>())

    println(drain(Countdown(4)))
    println(drain(Words(listOf("a", "bb", "ccc"))))

    val c = Counter()
    feed(c, listOf("abc", "de", ""))
    println("total=${c.total()}")
    val cs: Sink<CharSequence> = c
    cs.accept(StringBuilder("xyz"))
    println("total=${c.total()}")

    val b = Box(21).map { it * 2 }.map { "v$it" }
    println(b)
    println(Box(listOf(1, 2)).map { it.sum() })

    println(maxByValue(mapOf("a" to 3, "b" to 11, "c" to 7)))
    println(maxByValue(emptyMap<String, Int>()))

    val reg = Registry()
    reg.register(String::class, "text")
    reg.register(Number::class, "num")
    println(reg.labelOf("hi") + " " + reg.labelOf(4) + " " + reg.labelOf(true))

    val pairs: List<Pair<String, Int>> = listOf("x" to 1, "y" to 2)
    val asMap: Map<String, Int> = pairs.toMap()
    println(asMap.entries.map { (k, v) -> "$k$v" })
    val nums = listOf(4, 8, 15, 16, 23, 42)
    println(nums.fold(0L) { acc, n -> acc * 31 + n })
    println(nums.partition { it % 2 == 0 })
}
