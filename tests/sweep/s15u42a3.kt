// An inner class whose initializers and methods call the outer class's members from inside `apply`, `also`
// and `let`: each reads the outer instance through `this$0`, which the inlined lambda copies first.
class Registry(private val base: Int) {
    fun bump(n: Int): Int = base + n
    val label = "reg"

    inner class Session(private val tag: String) {
        private val items = ArrayList<Int>().apply { add(bump(1)) }
        private val more = ArrayList<Int>().also { it.add(bump(2)) }
        private val named = ArrayList<String>().apply { add(label + tag) }
        fun extra(): ArrayList<Int> = ArrayList<Int>().apply { add(bump(10)); add(base) }
        fun all(): List<Any> = listOf(items, more, named, extra(), label)
    }
}

fun main() {
    val reg = Registry(40)
    val s = reg.Session("-a")
    println(s.all())
    val t = reg.Session("-b")
    println(t.all().size)
}
