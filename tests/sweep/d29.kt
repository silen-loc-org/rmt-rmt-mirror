// A generic stack with bounded elements, nullable pops and a value-class element type.
@JvmInline
value class Frame(val depth: Int)

class Stack<T : Any> {
    private val items = ArrayList<T>()

    fun push(x: T): Stack<T> {
        items.add(x)
        return this
    }

    fun pop(): T? = if (items.isEmpty()) null else items.removeAt(items.size - 1)

    fun peek(): T? = items.lastOrNull()

    val size: Int get() = items.size

    fun drain(): List<T> {
        val out = ArrayList<T>()
        while (true) out.add(pop() ?: break)
        return out
    }

    fun <R : Any> mapAll(f: (T) -> R): Stack<R> {
        val s = Stack<R>()
        for (x in items) s.push(f(x))
        return s
    }
}

fun <T : Any> balanced(open: List<T>, close: List<T>): Boolean {
    val s = Stack<T>()
    for (x in open) s.push(x)
    for (c in close) {
        val top = s.pop() ?: return false
        if (top != c) return false
    }
    return s.size == 0
}

fun evalRpn(tokens: List<String>): Int? {
    val st = Stack<Int>()
    for (t in tokens) {
        val n = t.toIntOrNull()
        if (n != null) {
            st.push(n)
            continue
        }
        val b = st.pop() ?: return null
        val a = st.pop() ?: return null
        st.push(
            when (t) {
                "+" -> a + b
                "-" -> a - b
                "*" -> a * b
                else -> return null
            },
        )
    }
    return if (st.size == 1) st.pop() else null
}

fun main() {
    val frames = Stack<Frame>()
    frames.push(Frame(1)).push(Frame(2)).push(Frame(3))
    println(frames.size)
    println(frames.peek())
    println(frames.pop())
    println(frames.drain())
    println(frames.pop())
    println(frames.peek())

    val words = Stack<String>().push("a").push("b")
    println(words.mapAll { it.uppercase() }.drain())
    println(words.mapAll { it.length }.drain())
    println(words.size)
    val chars = Stack<Char>().push('(').push('[')
    println(balanced(listOf('(', '['), listOf(']', ')')))
    println(balanced(listOf('(', '['), listOf(')', ']')))
    println(balanced(listOf(Frame(0)), listOf(Frame(0))))
    println(balanced(listOf(Frame(0)), listOf()))
    println(chars.drain())

    println(evalRpn(listOf("3", "4", "+", "2", "*")))
    println(evalRpn(listOf("1", "+")))
    println(evalRpn(listOf("5", "1", "2", "+", "4", "*", "+", "3", "-")))
    println(evalRpn(listOf("2", "3", "/")))
    println(evalRpn(listOf("7", "8")))

    val lists = Stack<List<Long>>()
    lists.push(listOf(1L)).push(emptyList())
    println(lists.drain())
    val nullables = Stack<String>()
    println(nullables.pop())
    println(nullables.peek() ?: "empty")
    val many = Stack<Pair<Int, Frame>>()
    for (i in 1..3) many.push(i to Frame(i * 10))
    println(many.drain())
    println(many.size)
    val deep = Stack<Stack<Int>>()
    deep.push(Stack<Int>().push(1))
    println(deep.peek()?.peek())
    println(deep.pop()?.size)
}
