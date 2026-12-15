// An anonymous object whose superclass takes the enclosing class's type parameters (`object : LinkedHashMap<K, V>`
// in `Cache<K, V>`), with an override and a read of the outer parameter's values: run-time check of the metadata shape.
import java.util.LinkedHashMap

class Cache<K, V>(private val capacity: Int) {
    private val map = object : LinkedHashMap<K, V>(8, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<K, V>?): Boolean =
            size > capacity
    }

    fun put(key: K, value: V) {
        map[key] = value
    }

    fun keys(): List<K> = ArrayList(map.keys)
}

open class Pair2<A, B>(val first: A, val second: B) {
    fun swapped(): Pair2<B, A> = object : Pair2<B, A>(second, first) {}
}

fun main() {
    val cache = Cache<String, Int>(2)
    cache.put("a", 1)
    cache.put("b", 2)
    cache.put("c", 3)
    println(cache.keys())
    val p = Pair2("x", 7).swapped()
    println("${p.first} ${p.second}")
}
