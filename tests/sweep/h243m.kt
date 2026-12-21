class Ring<T>(private val cap: Int) : Iterable<T> {
    private val items = arrayOfNulls<Any?>(cap)
    private var head = 0
    private var size = 0

    fun push(v: T) {
        val idx = (head + size) % cap
        if (size < cap) {
            items[idx] = v
            size++
        } else {
            items[head] = v
            head = (head + 1) % cap
        }
    }

    @Suppress("UNCHECKED_CAST")
    operator fun get(i: Int): T {
        require(i in 0 until size) { "index $i out of $size" }
        return items[(head + i) % cap] as T
    }

    override fun iterator(): Iterator<T> = object : Iterator<T> {
        private var pos = 0
        override fun hasNext(): Boolean = pos < size
        override fun next(): T = get(pos++)
    }
}

class Fib : Sequence<Long> {
    override fun iterator(): Iterator<Long> = object : Iterator<Long> {
        var a = 0L
        var b = 1L
        override fun hasNext(): Boolean = true
        override fun next(): Long {
            val r = a
            a = b
            b += r
            return r
        }
    }
}

class Matrix(private val rows: Int, private val cols: Int) {
    private val data = Array(rows) { LongArray(cols) }
    operator fun get(r: Int, c: Int): Long = data[r][c]
    operator fun set(r: Int, c: Int, v: Long) {
        data[r][c] = v
    }
    operator fun times(o: Matrix): Matrix {
        val out = Matrix(rows, o.cols)
        for (i in 0 until rows) for (j in 0 until o.cols) {
            var s = 0L
            for (k in 0 until cols) s += this[i, k] * o[k, j]
            out[i, j] = s
        }
        return out
    }
    override fun toString(): String = data.joinToString(" / ") { it.joinToString(",") }
}

fun fibMatrix(n: Int): Long {
    var result = Matrix(2, 2).also { it[0, 0] = 1; it[1, 1] = 1 }
    val base = Matrix(2, 2).also {
        it[0, 0] = 1; it[0, 1] = 1; it[1, 0] = 1
    }
    var k = n
    var b = base
    while (k > 0) {
        if (k and 1 == 1) result = result * b
        b = b * b
        k = k shr 1
    }
    return result[0, 1]
}

fun main() {
    val ring = Ring<String>(3)
    for (w in listOf("a", "b", "c", "d", "e")) ring.push(w)
    println(ring.toList())
    println(ring[0] + ring[2])
    try {
        ring[5]
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    var joined = ""
    for (s in ring) joined += s.uppercase()
    println(joined)

    println(Fib().take(10).toList())
    println(Fib().first { it > 1000 })
    println(Fib().takeWhile { it < 60 }.filter { it % 2 == 0L }.toList())

    val it = listOf(5, 6, 7).iterator()
    var sum = 0
    while (it.hasNext()) sum += it.next()
    println(sum)

    val m = Matrix(2, 2)
    m[0, 0] = 2; m[0, 1] = 1; m[1, 0] = 0; m[1, 1] = 3
    println(m * m)
    println(fibMatrix(10))
    println(fibMatrix(50))
    println(List(5) { fibMatrix(it) })
    val nested = Ring<Ring<Int>>(2)
    nested.push(Ring<Int>(1).also { it.push(4) })
    println(nested[0][0])
}
