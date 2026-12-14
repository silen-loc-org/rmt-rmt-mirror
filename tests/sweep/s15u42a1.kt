// Inner class of a generic class: its supertype Iterator<T> takes the outer type argument (Bst<Int>.Cursor).
class Bst<T : Comparable<T>> {
    private val items = ArrayList<T>()
    fun add(v: T) { items.add(v) }
    inner class Cursor : Iterator<T> {
        private var i = 0
        override fun hasNext(): Boolean = i < items.size
        override fun next(): T = items[i++]
    }
}

fun main() {
    val b = Bst<Int>()
    b.add(20)
    b.add(45)
    b.add(40)
    val c = b.Cursor()
    println(c.asSequence().filter { it % 20 == 0 }.toList())
    println(if (c.hasNext()) c.next() % 7 else -1)
}
