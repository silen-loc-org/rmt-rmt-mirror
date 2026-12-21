class Vec(val x: Int, val y: Int) : Comparable<Vec> {
    operator fun plus(o: Vec) = Vec(x + o.x, y + o.y)
    operator fun minus(o: Vec) = Vec(x - o.x, y - o.y)
    operator fun times(k: Int) = Vec(x * k, y * k)
    operator fun unaryMinus() = Vec(-x, -y)
    override fun compareTo(other: Vec): Int =
        if (x != other.x) x.compareTo(other.x) else y.compareTo(other.y)
    override fun toString(): String = "<$x,$y>"
    override fun equals(other: Any?): Boolean = other is Vec && other.x == x && other.y == y
    override fun hashCode(): Int = 31 * x + y
}

class Grid(val w: Int, val h: Int) {
    private val cells = IntArray(w * h)
    operator fun get(x: Int, y: Int): Int = cells[y * w + x]
    operator fun set(x: Int, y: Int, v: Int) {
        cells[y * w + x] = v
    }
    operator fun contains(p: Vec): Boolean = p.x in 0 until w && p.y in 0 until h
    fun rowSums(): List<Int> = (0 until h).map { y -> (0 until w).sumOf { x -> this[x, y] } }
}

class Poly(private val coef: IntArray) {
    operator fun invoke(x: Int): Long {
        var acc = 0L
        for (i in coef.indices.reversed()) acc = acc * x + coef[i]
        return acc
    }
}

class Span(val lo: Int, val hi: Int) : Iterable<Int> {
    operator fun rangeTo(other: Int): Span = Span(lo, other)
    override fun iterator(): Iterator<Int> = object : Iterator<Int> {
        var cur = lo
        override fun hasNext(): Boolean = cur <= hi
        override fun next(): Int = cur++
    }
}

operator fun Int.rangeTo(v: Vec): List<Vec> = (this..v.x).map { Vec(it, v.y) }

class Money(cents: Long) : Comparable<Money> {
    private val c = cents
    operator fun plus(o: Money) = Money(c + o.c)
    operator fun div(n: Int) = Money(c / n)
    override fun compareTo(other: Money): Int = c.compareTo(other.c)
    override fun toString(): String = "$" + (c / 100) + "." + (c % 100).toString().padStart(2, '0')
}

fun main() {
    val a = Vec(1, 2)
    val b = Vec(3, -1)
    println(a + b)
    println(a - b)
    println(b * 3)
    println(-a)
    println(a < b)
    println(listOf(Vec(2, 1), Vec(1, 9), Vec(1, 3)).sorted())
    println(listOf(b, a).maxOrNull())
    println(Vec(1, 2) == a && a.hashCode() == Vec(1, 2).hashCode())

    val g = Grid(3, 2)
    g[0, 0] = 5
    g[2, 1] = 7
    g[1, 1] += 4
    println(g[1, 1] + g[2, 1])
    println(g.rowSums())
    println(Vec(2, 1) in g)
    println(Vec(3, 0) in g)

    val p = Poly(intArrayOf(1, -2, 3))
    println(p(0))
    println(p(2))
    println(p(-3))

    var total = 0
    for (i in Span(1, 4)) total += i
    println("span total $total")
    println((2..5).toList())
    println((1..Span(0, 0).hi).toList())
    println(2..Vec(3, 7))
    println((3..Vec(0, 1)).size)

    val m1 = Money(1999)
    val m2 = Money(501)
    println(m1 + m2)
    println((m1 + m2) / 3)
    println(maxOf(m1, m2))
    println(m1 > m2)

    val counts = IntArray(4)
    counts[2] += 3
    counts[2] *= 2
    counts[0]--
    println(counts.joinToString())
    val ch = Vec(4, 4)
    println(ch.x.coerceIn(0, 3) + ch.y.coerceAtLeast(9))
}
