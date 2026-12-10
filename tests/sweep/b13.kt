// Custom Iterator and Iterable implementations: a range with step, a ring buffer, and for loops over them.
class Stepped(private val from: Int, private val to: Int, private val step: Int) : Iterable<Int> {
    override fun iterator(): Iterator<Int> = object : Iterator<Int> {
        private var cur = from

        override fun hasNext(): Boolean = if (step > 0) cur <= to else cur >= to

        override fun next(): Int {
            val v = cur
            cur += step
            return v
        }
    }
}

class Ring<T>(capacity: Int) : Iterable<T> {
    private val slots = arrayOfNulls<Any?>(capacity)
    private var head = 0
    private var count = 0

    fun push(item: T) {
        val idx = (head + count) % slots.size
        if (count < slots.size) {
            slots[idx] = item
            count++
        } else {
            slots[head] = item
            head = (head + 1) % slots.size
        }
    }

    val size: Int get() = count

    override fun iterator(): Iterator<T> = RingIterator()

    private inner class RingIterator : Iterator<T> {
        private var seen = 0

        override fun hasNext(): Boolean = seen < count

        @Suppress("UNCHECKED_CAST")
        override fun next(): T {
            val v = slots[(head + seen) % slots.size] as T
            seen++
            return v
        }
    }
}

class Fib : Iterator<Long> {
    private var a = 0L
    private var b = 1L

    override fun hasNext(): Boolean = true

    override fun next(): Long {
        val r = a
        val t = a + b
        a = b
        b = t
        return r
    }
}

fun <T> Iterable<T>.firstWhereIndex(pred: (T) -> Boolean): Int {
    var i = 0
    for (x in this) {
        if (pred(x)) return i
        i++
    }
    return -1
}

fun main() {
    var total = 0
    for (v in Stepped(1, 10, 3)) {
        total += v
        print("$v ")
    }
    println("| total=$total")
    println(Stepped(10, 1, -4).toList())
    println(Stepped(5, 0, 1).count())

    val ring = Ring<String>(3)
    for (s in listOf("a", "b", "c", "d", "e")) ring.push(s)
    println("size=${ring.size}")
    val items = ring.toList()
    println(items)
    println(items.joinToString("") { it.uppercase() })
}
