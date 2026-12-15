// An inner class whose initializer calls `let` or `run` on a new collection, reading the outer class's member
// inside the lambda: the outer `this` is hoisted, and the receiver is copied after it.
class Registry(private val base: Int) {
    fun bump(n: Int): Int = base + n
    val label = "reg"

    inner class Session(private val tag: String) {
        private val items = ArrayList<Int>().let { it.add(bump(1)); it }
        fun all(): List<Any> = listOf(items, extra(), label + tag)
        fun extra(): ArrayList<Int> = ArrayList<Int>().let { it.add(bump(10)); it.add(base); it }
    }

    inner class Pair2(private val tag: String) {
        private val more = ArrayList<Int>().run { add(bump(2)); this }
        fun all(): List<Any> = listOf(more, tag)
    }
}

fun main() {
    val reg = Registry(40)
    val s = reg.Session("-a")
    println(s.all())
    val p = reg.Pair2("-b")
    println(p.all())
}
