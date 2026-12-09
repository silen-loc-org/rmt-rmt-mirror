// Generic stack with variance, star projections, reified `is T` checks, and generic arrays.
class Stack<T>(capacity: Int) {
    private val items = arrayOfNulls<Any?>(capacity)
    private var size = 0

    fun push(x: T): Boolean {
        if (size == items.size) return false
        items[size++] = x
        return true
    }

    @Suppress("UNCHECKED_CAST")
    fun pop(): T? {
        if (size == 0) return null
        size--
        val v = items[size]
        items[size] = null
        return v as T
    }

    fun peekAll(): List<T> = (size - 1 downTo 0).map { items[it] as T }
}

interface Source<out T> {
    fun next(): T
}

class Counter(private var n: Int) : Source<Int> {
    override fun next(): Int = n++
}

fun drain(src: Source<Any>, times: Int): List<Any> = List(times) { src.next() }

fun describeAll(list: List<*>): String = list.joinToString { if (it == null) "null" else it::class.simpleName ?: "?" }

inline fun <reified T> Any?.isOf(): Boolean = this is T

fun <T> fill(n: Int, make: (Int) -> T): Array<T?> {
    val out = arrayOfNulls<Any>(n)
    for (i in 0 until n) out[i] = make(i)
    @Suppress("UNCHECKED_CAST")
    return out as Array<T?>
}

fun main() {
    val s = Stack<String>(3)
    println(s.push("a") && s.push("b") && s.push("c"))
    println(s.push("d"))
    println(s.peekAll())
    println(s.pop())
    println(s.pop()?.uppercase())
    val nums = Stack<Int>(2)
    nums.push(7)
    println(nums.pop()!! + 1)
    println(drain(Counter(5), 3))
    println(describeAll(listOf(1, "x", null, 2.0)))
    println(listOf(1, "x").map { it.isOf<String>() })
    println(null.isOf<String>())
    val filled = fill(3) { it * it }
    println(filled.toList())
    println(filled.size)
    val strs: List<CharSequence> = listOf("ab", StringBuilder("cd"))
    println(strs.sumOf { it.length })
}
