// A cache with statistics: a generic class with a bounded key type, a lazily computed default via a
// lambda, eviction by an insertion-ordered LinkedHashMap, a stats data class with copy, and an
// extension function on the cache that reports hit ratio.
data class CacheStats(val hits: Int = 0, val misses: Int = 0, val evictions: Int = 0) {
    fun ratioPercent(): Int = if (hits + misses == 0) 0 else hits * 100 / (hits + misses)
}

class LruCache<K : Comparable<K>, V>(private val capacity: Int, private val loader: (K) -> V) {
    private val map = LinkedHashMap<K, V>()
    var stats = CacheStats()
        private set
    val evicted = mutableListOf<K>()

    fun get(key: K): V {
        val existing = map.remove(key)
        if (existing != null) {
            map[key] = existing
            stats = stats.copy(hits = stats.hits + 1)
            return existing
        }
        stats = stats.copy(misses = stats.misses + 1)
        val value = loader(key)
        map[key] = value
        if (map.size > capacity) {
            val oldest = map.keys.first()
            map.remove(oldest)
            evicted.add(oldest)
            stats = stats.copy(evictions = stats.evictions + 1)
        }
        return value
    }

    fun keysInOrder(): List<K> = map.keys.toList()

    fun sortedKeys(): List<K> = map.keys.sorted()

    fun peek(key: K): V? = map[key]
}

fun <K : Comparable<K>, V> LruCache<K, V>.report(): String =
    "keys=${keysInOrder()} ${stats.ratioPercent()}% evicted=${evicted.size}"

fun slowSquare(n: Int): Long = n.toLong() * n

fun main() {
    val cache = LruCache(3, ::slowSquare)
    val reads = listOf(1, 2, 3, 1, 4, 2, 5, 1, 1, 3)
    val results = reads.map { cache.get(it) }
    println(results)
    println(cache.report())
    println(cache.stats)
    println(cache.evicted)
    println(cache.keysInOrder())
    println(cache.sortedKeys())
    println(cache.peek(5))
    println(cache.peek(2))
    val names = LruCache<String, Int>(2) { s -> s.length * 10 }
    println(names.get("ab"))
    println(names.get("abc"))
    println(names.get("ab"))
    println(names.get("wxyz"))
    println(names.report())
    println(names.stats.copy(misses = 0))
    println(CacheStats().ratioPercent())
    println(names.stats == CacheStats(hits = 1, misses = 3, evictions = 1))
    println(cache.stats.hits + cache.stats.misses)
}
