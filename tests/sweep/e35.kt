// Custom collections: a ring buffer that implements Iterable and has get and set operators, an iterator
// class written by hand, a range over a custom step type with rangeTo and iterator, and a Sequence built with
// a lambda-based generator, all printed.
class Ring<T>(private val capacity: Int) : Iterable<T> {
    private val slots = arrayOfNulls<Any?>(capacity)
    private var head = 0
    var size = 0
        private set

    fun push(x: T): T? {
        val idx = (head + size) % capacity
        return if (size == capacity) {
            val dropped = slots[head]
            slots[head] = x
            head = (head + 1) % capacity
            dropped as T?
        } else {
            slots[idx] = x
            size++
            null
        }
    }

    operator fun get(i: Int): T {
        require(i in 0 until size) { "index $i outside 0..${size - 1}" }
        @Suppress("UNCHECKED_CAST")
        return slots[(head + i) % capacity] as T
    }

    operator fun set(i: Int, v: T) {
        require(i in 0 until size) { "index $i" }
        slots[(head + i) % capacity] = v
    }

    override fun iterator(): Iterator<T> = object : Iterator<T> {
        private var pos = 0
        override fun hasNext(): Boolean = pos < size
        override fun next(): T {
            if (!hasNext()) throw NoSuchElementException("ring exhausted at $pos")
            return this@Ring[pos++]
        }
    }
}

data class Step(val value: Int)

class Stepped(val from: Int, val to: Int, val by: Int) : Iterable<Int> {
    override fun iterator(): Iterator<Int> = object : Iterator<Int> {
        var cur = from
        override fun hasNext(): Boolean = if (by > 0) cur <= to else cur >= to
        override fun next(): Int {
            val out = cur
            cur += by
            return out
        }
    }
}

infix fun Int.stepTo(end: Int): Stepped = Stepped(this, end, if (this <= end) 1 else -1)

fun squares(): Sequence<Int> = generateSequence(1) { it + 1 }.map { it * it }

fun main() {
    val ring = Ring<String>(3)
    println(ring.push("a"))
    println(ring.push("b"))
    println(ring.push("c"))
    println(ring.push("d"))
    println(ring.size)
    println(ring.toList())
    ring[0] = "B"
    println(ring[0] + ring[2])
    for (s in ring) print("$s;")
    println()
    try {
        ring[5]
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    val it = ring.iterator()
    it.next()
    it.next()
    it.next()
    try {
        it.next()
    } catch (e: NoSuchElementException) {
        println(e.message)
    }
    println(ring.joinToString("-") { it.uppercase() })
    val counts = Ring<Int>(4)
    (1..6).forEach { counts.push(it * 10) }
    println(counts.sumOf { it })
    println((1 stepTo 7).toList())
    println((10 stepTo 2).toList())
    println((0..10 step 5).toList())
    println(squares().take(5).toList())
    println(squares().filter { it % 2 == 1 }.take(3).toList())
    println(Step(3) == Step(3))
}
