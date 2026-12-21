data class Vec(val x: Int, val y: Int) : Comparable<Vec> {
    operator fun plus(o: Vec) = Vec(x + o.x, y + o.y)

    operator fun minus(o: Vec) = Vec(x - o.x, y - o.y)

    operator fun times(k: Int) = Vec(x * k, y * k)

    operator fun unaryMinus() = Vec(-x, -y)

    operator fun get(i: Int): Int = when (i) {
        0 -> x
        1 -> y
        else -> throw IndexOutOfBoundsException("index $i")
    }

    override fun compareTo(other: Vec): Int = compareValuesBy(this, other, { it.x }, { it.y })

    override fun toString() = "<$x,$y>"
}

class Grid(val w: Int, val h: Int) : Iterable<Vec> {
    private val cells = IntArray(w * h)

    operator fun get(p: Vec): Int = cells[p.y * w + p.x]

    operator fun set(p: Vec, v: Int) {
        cells[p.y * w + p.x] = v
    }

    operator fun contains(p: Vec): Boolean = p.x in 0 until w && p.y in 0 until h

    override fun iterator(): Iterator<Vec> = sequence {
        for (y in 0 until h) for (x in 0 until w) yield(Vec(x, y))
    }.iterator()

    operator fun invoke(p: Vec): Int = if (p in this) this[p] else -1
}

class Money2(val cents: Long) {
    operator fun inc(): Money2 = Money2(cents + 1)

    operator fun dec(): Money2 = Money2(cents - 1)

    operator fun plus(o: Long): Money2 = Money2(cents + o)

    override fun toString() = "$" + cents / 100 + "." + (cents % 100).toString().padStart(2, '0')
}

class Bag<T> {
    private val items = mutableListOf<T>()

    operator fun plusAssign(x: T) {
        items.add(x)
    }

    operator fun minusAssign(x: T) {
        items.remove(x)
    }

    operator fun component1() = items.size

    operator fun component2() = items.firstOrNull()

    override fun toString() = "Bag$items"
}

fun main() {
    val a = Vec(1, 2)
    val b = Vec(3, -4)
    println(a + b)
    println(a - b)
    println(a * 3)
    println(-b)
    println(a[0] + a[1])
    println(runCatching { a[2] }.exceptionOrNull()?.message)
    println(listOf(b, a, Vec(1, -1)).sorted())
    println(a < b)
    println(maxOf(a, b))

    val g = Grid(3, 2)
    g[Vec(1, 0)] = 5
    g[Vec(2, 1)] += 4
    g[Vec(2, 1)] *= 3
    println(g[Vec(2, 1)])
    println(g(Vec(1, 0)))
    println(g(Vec(9, 9)))
    println(Vec(0, 1) in g)
    println(Vec(3, 0) in g)
    var sum = 0
    for (p in g) sum += p.x * 10 + p.y
    println(sum)
    println(g.count { g[it] != 0 })

    var m = Money2(1999)
    m++
    println(m)
    m--
    m--
    println(m + 5)
    println(m)

    val bag = Bag<String>()
    bag += "x"
    bag += "y"
    bag += "x"
    bag -= "x"
    println(bag)
    val (n, first) = bag
    println("$n $first")
    val empty = Bag<Int>()
    val (n2, f2) = empty
    println("$n2 $f2")
}
