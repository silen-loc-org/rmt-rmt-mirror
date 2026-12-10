// A generic stack with an iterator, a bracket matcher that uses it, and exceptions for underflow.
class Stack<T> : Iterable<T> {
    private val items = ArrayList<T>()

    val size: Int get() = items.size

    fun isEmpty(): Boolean = items.isEmpty()

    fun push(x: T) {
        items.add(x)
    }

    fun pop(): T {
        if (items.isEmpty()) throw IllegalStateException("underflow")
        return items.removeAt(items.size - 1)
    }

    fun peekOrNull(): T? = items.lastOrNull()

    override fun iterator(): Iterator<T> = items.asReversed().iterator()
}

val PAIRS = mapOf(')' to '(', ']' to '[', '}' to '{')

sealed class Verdict {
    object Ok : Verdict()

    data class Unmatched(val at: Int, val c: Char) : Verdict()

    data class Mismatch(val at: Int, val open: Char, val close: Char) : Verdict()

    data class Unclosed(val count: Int) : Verdict()

    override fun toString(): String = when (this) {
        Ok -> "ok"
        is Unmatched -> "unmatched '$c' at $at"
        is Mismatch -> "expected close for '$open' at $at, got '$close'"
        is Unclosed -> "$count unclosed"
    }
}

fun balanced(s: String): Verdict {
    val st = Stack<Char>()
    for ((i, c) in s.withIndex()) {
        when (c) {
            '(', '[', '{' -> st.push(c)
            ')', ']', '}' -> {
                if (st.isEmpty()) return Verdict.Unmatched(i, c)
                val open = st.pop()
                if (open != PAIRS[c]) return Verdict.Mismatch(i, open, c)
            }
        }
    }
    return if (st.isEmpty()) Verdict.Ok else Verdict.Unclosed(st.size)
}

fun main() {
    val samples = listOf("(a[b]{c})", "(]", "())", "((x)", "{[()()]}", "")
    for (s in samples) println("'$s': ${balanced(s)}")
    val st = Stack<String>()
    st.push("a")
    st.push("b")
    st.push("c")
    println(st.joinToString(","))
    println(st.pop() + st.pop())
    println(st.size)
    println(st.peekOrNull())
    st.pop()
    println(st.peekOrNull() ?: "empty")
    try {
        st.pop()
    } catch (e: IllegalStateException) {
        println("error: ${e.message}")
    }
    val nums = Stack<Int>().also { s -> (1..4).forEach { s.push(it * it) } }
    println(nums.sumOf { it })
    println(nums.first())
}
