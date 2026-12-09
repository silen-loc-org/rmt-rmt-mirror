// An anonymous object in a member function reads a constructor property of the enclosing class.
interface Cursor {
    fun hasNext(): Boolean
    fun next(): Int
}

class Span(val from: Int, val to: Int) {
    fun cursor(): Cursor = object : Cursor {
        private val first = from
        override fun hasNext() = first <= to
        override fun next(): Int = first
    }
}

fun main() {
    val c = Span(5, 8).cursor()
    println(c.next())
    println(c.hasNext())
}
