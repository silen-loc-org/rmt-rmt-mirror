// operator fun iterator on a class, operator get and set, contains, and an extension on Iterable.
class Matrix(val rows: Int, val cols: Int) {
    private val data = DoubleArray(rows * cols)

    operator fun get(r: Int, c: Int): Double = data[r * cols + c]

    operator fun set(r: Int, c: Int, v: Double) {
        data[r * cols + c] = v
    }

    operator fun contains(v: Double): Boolean = data.any { it == v }

    operator fun iterator(): Iterator<Double> = data.iterator()

    fun row(r: Int): List<Double> = (0 until cols).map { this[r, it] }

    override fun toString(): String = (0 until rows).joinToString("\n") { r ->
        row(r).joinToString(" ") { "%.1f".format(it) }
    }
}

class Schedule(private val slots: MutableList<String>) {
    operator fun iterator(): Iterator<String> = slots.iterator()

    operator fun get(i: Int): String = slots.getOrElse(i) { "free" }

    operator fun plusAssign(s: String) {
        slots.add(s)
    }
}

class Range2(val start: Int, val end: Int) {
    operator fun contains(x: Int): Boolean = x in start..end

    operator fun rangeTo(other: Int): Range2 = Range2(start, other)

    override fun toString(): String = "R($start,$end)"
}

fun <T> Iterable<T>.countWhere(pred: (T) -> Boolean): Int {
    var n = 0
    for (x in this) if (pred(x)) n++
    return n
}

fun main() {
    val m = Matrix(2, 3)
    for (r in 0 until 2) for (c in 0 until 3) m[r, c] = (r * 3 + c).toDouble()
    println(m)
    m[1, 1] += 10.0
    println(m[1, 1])
    println(4.0 in m)
    println(99.0 in m)
    var sum = 0.0
    for (v in m) sum += v
    println("sum=$sum")
    println(m.row(0))
    println(m.row(1).countWhere { it > 2.0 })

    val sched = Schedule(mutableListOf("standup", "review"))
    sched += "retro"
    for (s in sched) print("[$s]")
    println()
    println(sched[1])
    println(sched[9])

    val r = Range2(1, 5)
    println(3 in r)
    println(r..9)
    println(6 in (r..9))

    val words = listOf("alpha", "beta", "gamma", "delta")
    println(words.countWhere { it.length == 5 })
    println(listOf(sched[0], sched[1]).countWhere { it.startsWith("re") })
    val sizes = IntArray(3) { it * it }
    println(sizes.toList().countWhere { it > 0 })
    val lookup = mutableMapOf<String, Int>()
    for ((i, w) in words.withIndex()) lookup[w] = i
    println(lookup)
    val mat2 = Matrix(1, 1).also { it[0, 0] = 2.5 }
    println(mat2[0, 0] * 2)
}
