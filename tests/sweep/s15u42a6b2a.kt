abstract class C<T> : AbstractList<T>() {
    override val size: Int get() = 2
    override fun get(index: Int): T = throw IndexOutOfBoundsException()
}

class CI : C<Int>() {
    override fun get(index: Int): Int = index * 10
}

abstract class Direct<T> : List<T> {
    override val size: Int get() = 1
}

class AL : AbstractList<String>() {
    override val size: Int get() = 2
    override fun get(index: Int): String = if (index == 0) "a" else "b"
}

fun main() {
    val c = CI()
    println(c.contains(10))
    println(c.indexOf(20))
    println(c.lastIndexOf(0))
    println(c.size)
    val a = AL()
    println(a.contains("b"))
    println(a.lastIndexOf("a"))
    val d: Direct<String>? = null
    println(d == null)
}
