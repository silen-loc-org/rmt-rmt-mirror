// Row 15u38u7: a property initializer of an inner class that reads a member of the outer class (refused by `this` of Holder, not generic-specific).
class Holder<T>(val item: String) {
    inner class Node(val depth: Int) {
        val label: String = item + depth
    }

    fun start(): Int = Node(0).label.length
}

fun main() {
    println(Holder<Int>("ab").start())
}
