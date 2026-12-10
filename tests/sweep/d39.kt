// A generic LRU-style cache keyed by value classes, with getOrPut, eviction and hit statistics.
@JvmInline
value class CacheKey(val path: String)

@JvmInline
value class Bytes(val n: Long)

class LruCache<K, V>(private val capacity: Int) {
    private val entries = LinkedHashMap<K, V>()
    var hits = 0
        private set
    var misses = 0
        private set

    fun get(key: K, load: (K) -> V): V {
        val existing = entries.remove(key)
        if (existing != null) {
            hits++
            entries[key] = existing
            return existing
        }
        misses++
        val fresh = load(key)
        entries[key] = fresh
        if (entries.size > capacity) {
            val oldest = entries.keys.first()
            entries.remove(oldest)
        }
        return fresh
    }

    fun keys(): List<K> = entries.keys.toList()
    fun snapshot(): Map<K, V> = LinkedHashMap(entries)
}

fun sizeOf(path: CacheKey): Bytes = Bytes(path.path.length.toLong() * 100L)

fun main() {
    val cache = LruCache<CacheKey, Bytes>(2)
    val paths = listOf("a/x", "b/y", "a/x", "c/z", "b/y", "a/x").map { CacheKey(it) }
    val sizes = paths.map { cache.get(it, ::sizeOf) }
    println(sizes)
    println(cache.hits)
    println(cache.misses)
    println(cache.keys())
    println(cache.snapshot())

    val strCache = LruCache<String, List<Int>>(3)
    for (w in listOf("one", "two", "one", "three", "four")) {
        val v = strCache.get(w) { s -> s.map { it.code } }
        println("$w -> $v")
    }
    println(strCache.keys())
    println(strCache.hits to strCache.misses)

    val charCache = LruCache<Char, Boolean>(1)
    println("aab".map { charCache.get(it) { c -> c in "ab" } })
    println(charCache.keys())

    val optCache = LruCache<Long, String?>(2)
    println(optCache.get(1L) { null })
    println(optCache.get(1L) { "never" })
    println(optCache.get(2L) { it.toString() })
    println(optCache.snapshot())
    println(optCache.hits)

    val nested = LruCache<Int, Map<String, Int>>(4)
    val tables = (1..5).map { nested.get(it % 3) { k -> mapOf("k" to k) } }
    println(tables)
    println(nested.misses)
    println(nested.snapshot().keys)

    val doubles = LruCache<Double, Double>(2)
    println(listOf(0.5, 0.25, 0.5).map { doubles.get(it) { x -> x * x } })
    println(doubles.keys())
    val pairs = LruCache<Pair<Int, Int>, Long>(2)
    println(pairs.get(1 to 2) { (a, b) -> (a * b).toLong() })
    println(pairs.get(1 to 2) { 0L })
    println(pairs.snapshot())
    val bools = LruCache<Boolean, Char>(2)
    println(bools.get(true) { 'T' })
    println(bools.get(false) { 'F' })
    println(bools.snapshot())
}
