import java.util.LinkedHashMap

class LruCache<K, V>(private val capacity: Int) {
    private val map = object : LinkedHashMap<K, V>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<K, V>?): Boolean =
            size > capacity
    }

    fun get(key: K, load: (K) -> V): V = map.getOrPut(key) { load(key) }

    fun keys(): List<K> = ArrayList(map.keys)
}

fun main() {
    val cache = LruCache<String, Int>(2)
    println(cache.get("a") { it.length })
    println(cache.get("bb") { it.length })
    println(cache.keys())
}
