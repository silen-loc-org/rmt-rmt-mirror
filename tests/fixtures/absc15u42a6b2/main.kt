abstract class S<T> : AbstractSet<T>() {
    override val size: Int get() = 0
    override fun iterator(): Iterator<T> = throw IllegalStateException()
}

abstract class M<K, V> : AbstractMap<K, V>() {
    override val entries: Set<Map.Entry<K, V>> get() = emptySet()
}

abstract class Col<T> : AbstractCollection<T>() {
    override val size: Int get() = 0
    override fun iterator(): Iterator<T> = throw IllegalStateException()
}

fun main() {
    val s: S<String>? = null
    val m: M<String, Int>? = null
    val c: Col<Int>? = null
    println(s == null)
    println(m == null)
    println(c == null)
}
