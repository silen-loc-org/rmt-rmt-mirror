import java.util.LinkedHashMap

class LruCache<K, V>(private val capacity: Int) {
    private val map = object : LinkedHashMap<K, V>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<K, V>?): Boolean =
            size > capacity
    }

    fun get(key: K, load: (K) -> V): V = map.getOrPut(key) { load(key) }

    fun keys(): List<K> = ArrayList(map.keys)

    val size: Int
        get() = map.size
}

fun main() {
    val cache = LruCache<String, Int>(2)
    var loads = 0
    val loader: (String) -> Int = { k -> loads++; k.length * 10 }
    println(cache.get("a", loader))
    println(cache.get("bb", loader))
    println(cache.get("a", loader))
    println(cache.get("ccc", loader))
    println("keys=${cache.keys()} size=${cache.size} loads=$loads")
}
