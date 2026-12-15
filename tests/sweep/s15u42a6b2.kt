abstract class Bag<T> : AbstractCollection<T>() {
    override val size: Int get() = 2
    override fun iterator(): Iterator<T> = listOf<T>().iterator()
}

abstract class Keys<K, V> : AbstractMap<K, V>() {
    override val entries: Set<Map.Entry<K, V>> get() = emptySet()
}

abstract class Pair2<T> : AbstractSet<T>() {
    override val size: Int get() = 0
    override fun iterator(): Iterator<T> = listOf<T>().iterator()
}

fun main() {
    val b: Bag<String>? = null
    val k: Keys<String, Int>? = null
    val p: Pair2<Int>? = null
    println(b == null)
    println(k == null)
    println(p == null)
}
