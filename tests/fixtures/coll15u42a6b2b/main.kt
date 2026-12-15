class D : AbstractList<String>() {
    override val size: Int get() = 2
    override fun get(index: Int): String = "x"
}

class S : AbstractSet<String>() {
    override val size: Int get() = 1
    override fun iterator(): Iterator<String> = listOf("a").iterator()
}

fun main() {
    val d = D()
    println(d.get(0))
    println(d.contains("x"))
    println(d.indexOf("x"))
    println(S().contains("a"))
}
