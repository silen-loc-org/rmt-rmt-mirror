// Row 15u38u2: an inner class of a generic class reads the outer type parameter in its supertype and members.
class Ring<T>(capacity: Int) : Iterable<T> {
    private val slots = arrayOfNulls<Any?>(capacity)
    private var count = 0

    fun push(item: T) {
        slots[count % slots.size] = item
        count++
    }

    override fun iterator(): Iterator<T> = Walker()

    private inner class Walker : Iterator<T> {
        private var seen = 0

        override fun hasNext(): Boolean = seen < count && seen < slots.size

        @Suppress("UNCHECKED_CAST")
        override fun next(): T {
            val v = slots[seen] as T
            seen++
            return v
        }
    }
}

class Box<T>(val v: T) {
    inner class Peek {
        fun get(): T = v
    }

    fun peek(): T = Peek().get()
}

fun main() {
    val ring = Ring<String>(3)
    ring.push("a")
    ring.push("b")
    println(ring.toList())
    println(Box("x").peek())
}
