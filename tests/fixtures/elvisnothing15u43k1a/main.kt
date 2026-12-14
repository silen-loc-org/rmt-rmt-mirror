// `x ?: error(..)` in expression bodies and blocks: an inline Nothing call on the right leaves its line behind
// once more (offset 0). A non-inline Nothing (`throw`, `fail(..)`) does not.
class Stack(private val items: ArrayDeque<Long>) {
    private fun pop(): Long = items.removeLastOrNull() ?: error("stack underflow")

    fun popBlock(): Long {
        return items.removeLastOrNull() ?: error("stack underflow")
    }

    fun popVal(): Long {
        val v = items.removeLastOrNull() ?: error("stack underflow")
        return v
    }

    fun popThrow(): Long = items.removeLastOrNull() ?: throw IllegalStateException("empty")

    fun popFail(): Long = items.removeLastOrNull() ?: fail("empty")

    fun popLast(): Long = items.removeLastOrNull() ?: error("e")

    fun run(): Long = pop() + popBlock() + popVal()
}

fun fail(message: String): Nothing = throw IllegalStateException(message)

fun main() {
    val s = Stack(ArrayDeque(listOf(1L, 2L, 3L, 4L, 5L, 6L)))
    println(s.run())
    println(s.popThrow() + s.popFail() + s.popLast())
}
