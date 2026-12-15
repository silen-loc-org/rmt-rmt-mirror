abstract class C<T> : AbstractList<T>() {
    override val size: Int get() = 0
    override fun get(index: Int): T = throw IndexOutOfBoundsException()
}

abstract class Direct<T> : List<T>

abstract class AnyList : List<Any>

fun main() {
    val c: C<Int>? = null
    val d: Direct<String>? = null
    val a: AnyList? = null
    println(c == null)
    println(d == null)
    println(a == null)
}
