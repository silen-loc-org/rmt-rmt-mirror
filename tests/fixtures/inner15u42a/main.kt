class Bst<T : Comparable<T>> {
    inner class Cursor : Iterator<T> {
        override fun hasNext(): Boolean = false
        override fun next(): T = throw Exception()
    }
}

fun main() {
    val c = Bst<Int>().Cursor()
    println(c.asSequence().filter { it % 20 == 0 }.toList())
}
