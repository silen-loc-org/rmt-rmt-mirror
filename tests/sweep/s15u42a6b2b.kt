class D : AbstractList<String>() {
    override val size: Int get() = 3
    override fun get(index: Int): String = "v" + index
}

class S : AbstractSet<String>() {
    override val size: Int get() = 2
    override fun iterator(): Iterator<String> = listOf("a", "b").iterator()
}

fun main() {
    val d = D()
    println(d.size)
    println(d.get(1))
    println(d.contains("v2"))
    println(d.contains("zz"))
    println(d.indexOf("v0"))
    println(d.lastIndexOf("v2"))
    val a: Collection<Any?> = d
    println(a.contains(3))
    println(a.contains("v1"))
    val s = S()
    println(s.contains("b"))
    println(s.contains("c"))
}
