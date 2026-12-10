// `peek()!!` of an erased `T?` (`T : Comparable<T>`) is cast to the expression's class before its member is read.
class Box<T : Comparable<T>>(val x: T) {
    fun peek(): T? = x
}

data class P(val at: Int) : Comparable<P> {
    override fun compareTo(other: P): Int = at.compareTo(other.at)
}

fun main() {
    val b = Box(P(1))
    println(b.peek()!!.at)
    val q = b.peek()
    println(q!!.at)
}
