// `size`, `keys`, `values` and `entries` of source classes extending the collections: the `size` of
// `AbstractList`/`AbstractSet` subclasses and the `keySet`/`values`/`entrySet` of an `AbstractMap` subclass
// are called as Java methods (row 15u42a6b2ba).
class D : AbstractList<String>() {
    override val size: Int get() = 2
    override fun get(index: Int): String = "x"
}

class S : AbstractSet<String>() {
    override val size: Int get() = 1
    override fun iterator(): Iterator<String> = listOf("a").iterator()
}

class M : AbstractMap<String, Int>() {
    override val size: Int get() = 3
    override val entries: Set<Map.Entry<String, Int>> get() = emptySet()
}

class Q : AbstractList<String>() {
    override fun get(index: Int): String = "q"
    override val size: Int get() = 7
}

fun total(xs: Collection<String>): Int = xs.size

fun main() {
    val d = D()
    println(d.size)
    println(d.get(0))
    println(d.contains("x"))
    println(S().size)
    println(total(d))
    val m = M()
    println(m.size)
    println(m.entries.size)
    println(m.keys.size)
    println(m.values.size)
    println(Q().size)
}
