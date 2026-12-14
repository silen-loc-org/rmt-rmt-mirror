// `?: error(..)` over a primitive and a reference, in expression bodies, blocks and a loop, run on the JVM.
class Stack(private val items: ArrayDeque<Long>, private val names: ArrayDeque<String>) {
    fun pop(): Long = items.removeLastOrNull() ?: error("stack underflow")

    fun popBlock(): Long {
        return items.removeLastOrNull() ?: error("stack underflow ${items.size}")
    }

    fun name(): String {
        val n = names.removeLastOrNull() ?: error("no name")
        return n
    }

    fun nameExpr(): String = names.removeLastOrNull() ?: error("no name")
}

fun drain(s: Stack, count: Int): Long {
    var total = 0L
    var i = 0
    while (i < count) {
        total += s.pop()
        i++
    }
    return total
}

fun main() {
    val s = Stack(ArrayDeque(listOf(1L, 2L, 3L, 4L)), ArrayDeque(listOf("a", "b")))
    println(drain(s, 2))
    println(s.popBlock())
    println(s.name() + s.nameExpr())
    val empty = Stack(ArrayDeque(), ArrayDeque())
    try {
        empty.pop()
    } catch (e: IllegalStateException) {
        println("caught " + e.message)
    }
    try {
        empty.nameExpr()
    } catch (e: IllegalStateException) {
        println("caught " + e.message)
    }
}
