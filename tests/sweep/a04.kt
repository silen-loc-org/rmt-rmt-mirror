// Operator overloading: plus, get, set, invoke, compareTo, contains, rangeTo.
data class Vec(val x: Int, val y: Int) : Comparable<Vec> {
    operator fun plus(o: Vec): Vec = Vec(x + o.x, y + o.y)
    operator fun minus(o: Vec): Vec = Vec(x - o.x, y - o.y)
    operator fun times(k: Int): Vec = Vec(x * k, y * k)
    operator fun unaryMinus(): Vec = Vec(-x, -y)

    override fun compareTo(other: Vec): Int =
        (x * x + y * y).compareTo(other.x * other.x + other.y * other.y)
}

class Grid(val w: Int, val h: Int) {
    private val cells = IntArray(w * h)

    operator fun get(x: Int, y: Int): Int = cells[y * w + x]

    operator fun set(x: Int, y: Int, v: Int) {
        cells[y * w + x] = v
    }

    operator fun contains(p: Vec): Boolean = p.x in 0 until w && p.y in 0 until h

    operator fun invoke(): Int = cells.sum()
}

class Span(val lo: Int, val hi: Int) : Iterable<Int> {
    operator fun contains(v: Int): Boolean = v in lo..hi

    override fun iterator(): Iterator<Int> = (lo..hi).iterator()
}

operator fun Int.rangeTo(v: Vec): List<Vec> = (this..v.x).map { Vec(it, v.y) }

class Counter {
    private var n = 0

    operator fun inc(): Counter {
        n += 2
        return this
    }

    override fun toString(): String = "Counter($n)"
}

fun main() {
    val a = Vec(1, 2)
    val b = Vec(3, -4)
    println(a + b)
    println(a - b)
    println(a * 3)
    println(-b)
    println(a < b)
    println(maxOf(a, b))
    val grid = Grid(4, 3)
    grid[1, 2] = 7
    grid[3, 0] += 5
    grid[1, 2] = grid[1, 2] * 2
    println(grid[1, 2])
    println(grid())
    println(Vec(2, 1) in grid)
    println(Vec(4, 1) in grid)
    val span = Span(3, 6)
    println(4 in span)
    println(9 in span)
    println(span.sum())
    println(1..a)
    println(0..Vec(2, 5))
    var c = Counter()
    println(c++)
    println(++c)
    val sorted = listOf(b, a, Vec(0, 0)).sorted()
    println(sorted)
    println(b.copy(y = 0).compareTo(a))
}
