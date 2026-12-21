class LruCache<K, V>(private val capacity: Int) : LinkedHashMap<K, V>(16, 0.75f, true) {
    var evictions = 0
        private set

    override fun removeEldestEntry(eldest: MutableMap.MutableEntry<K, V>?): Boolean {
        val full = size > capacity
        if (full) {
            evictions++
            println("evict ${eldest?.key}")
        }
        return full
    }

    fun getOr(key: K, compute: (K) -> V): V {
        val hit = get(key)
        if (hit != null) return hit
        val v = compute(key)
        put(key, v)
        return v
    }
}

class CountingLoader {
    var loads = 0
    fun load(k: String): Int {
        loads++
        return k.length * 100 + k.hashCode() % 7
    }
}

fun <K, V> LinkedHashMap<K, V>.snapshot(): String =
    entries.joinToString(prefix = "[", postfix = "]") { "${it.key}=${it.value}" }

fun main() {
    val cache = LruCache<String, Int>(3)
    val loader = CountingLoader()
    val keys = listOf("ab", "cde", "ab", "f", "cde", "gh", "ab", "ij", "f")
    for (k in keys) {
        val v = cache.getOr(k) { loader.load(it) }
        println("$k -> $v  ${cache.snapshot()}")
    }
    println("loads=${loader.loads} evictions=${cache.evictions} size=${cache.size}")
    println("keys=${cache.keys.toList()}")
    println("contains cde: ${cache.containsKey("cde")} contains ab: ${cache.containsKey("ab")}")

    val plain = object : LinkedHashMap<Int, String>(4, 0.75f, false) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<Int, String>?): Boolean = size > 2
    }
    for (i in 1..5) plain[i] = "v$i"
    println(plain)
    plain.getOrPut(4) { "never" }
    plain[6] = "v6"
    println(plain.entries.map { it.key })

    val counts = LruCache<Char, Int>(2)
    "mississippi".forEach { c -> counts[c] = (counts[c] ?: 0) + 1 }
    println("counts=${counts.snapshot()} evictions=${counts.evictions}")
    println(counts.remove('s'))
    println(counts.isEmpty())
}
