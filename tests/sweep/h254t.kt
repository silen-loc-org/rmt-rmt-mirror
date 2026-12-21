class Lru<K, V>(private val cap: Int) : LinkedHashMap<K, V>(16, 0.75f, true) {
    var evictions = 0

    override fun removeEldestEntry(eldest: MutableMap.MutableEntry<K, V>?): Boolean {
        val over = size > cap
        if (over) evictions++
        return over
    }
}

class Memo<A, R>(private val f: (A) -> R) {
    private val cache = Lru<A, R>(3)
    var calls = 0
        private set

    operator fun invoke(a: A): R = cache[a] ?: run {
        calls++
        f(a).also { cache[a] = it }
    }

    val stats: String by lazy { "calls=$calls evict=${cache.evictions}" }

    fun keys(): List<A> = cache.keys.toList()
}

inline fun <reified T> typedOr(x: Any?, default: T): T = x as? T ?: default

inline fun <reified T : Any> allOfType(xs: Collection<*>): List<T> = xs.filterIsInstance<T>()

class Timeline(private val start: Int) {
    private val marks = ArrayList<Pair<String, Int>>()

    fun mark(label: String, dt: Int): Timeline {
        val last = marks.lastOrNull()?.second ?: start
        marks += label to last + dt
        return this
    }

    fun build(): List<String> = marks.map { (label, t) -> "${label.padEnd(6)}@${t.toString().padStart(3)}" }
}

fun longestWords(words: List<String>): List<String> {
    val byLen = object : Comparator<String> {
        override fun compare(a: String, b: String): Int = a.length.compareTo(b.length)
    }
    val sorted = words.sortedWith(byLen.reversed().thenBy { it })
    return sorted.take(3)
}

fun main() {
    val square = Memo<Int, Long> { n -> n.toLong() * n }
    val results = listOf(1, 2, 3, 1, 2, 4, 1, 5, 3)
    println(results.map { square(it) })
    println("after loop: ${square.calls} calls")
    println(square.keys())
    println(square.stats)
    println(square(9))
    println(square.stats)
    println(square.calls)

    val lenMemo = Memo<String, Int> { s -> s.count { it in "aeiou" } }
    val vowels = listOf("banana", "kiwi", "banana", "sky", "kiwi")
    println(vowels.sumOf { lenMemo(it) })
    println(lenMemo.stats)

    println(typedOr<Int>("12", 0) + typedOr(12, -1))
    println(typedOr<String>(null, "dflt"))
    println(allOfType<Number>(listOf(1, "a", 2.5, 'c', 4L)))
    println(allOfType<CharSequence>(setOf("p", "q")).joinToString("+"))

    val tl = Timeline(100).mark("boot", 15).mark("load", 40).mark("ready", 5)
    tl.build().forEach { println(it) }

    println(longestWords(listOf("pear", "fig", "banana", "kiwi", "apple", "plum")))

    val lazyCounter = object {
        var reads = 0
        val value: Int by lazy { reads++; 41 + reads }
    }
    println(lazyCounter.value + lazyCounter.value)
    println("reads=${lazyCounter.reads}")

    val lru = Lru<String, Int>(2)
    lru["a"] = 1
    lru["b"] = 2
    lru["a"]
    lru["c"] = 3
    println(lru.keys.toList() to lru.evictions)
    lru["d"] = 4
    println(lru.keys.toList() to lru.evictions)
}
