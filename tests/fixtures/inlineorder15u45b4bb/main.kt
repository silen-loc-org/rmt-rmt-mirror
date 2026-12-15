// Extension functions and properties, and operator overloading on a value class-like type.
data class Vec(val x: Int, val y: Int) {
    operator fun plus(o: Vec) = Vec(x + o.x, y + o.y)
    operator fun minus(o: Vec) = Vec(x - o.x, y - o.y)
    operator fun times(k: Int) = Vec(x * k, y * k)
    operator fun unaryMinus() = Vec(-x, -y)
    operator fun get(i: Int): Int = if (i == 0) x else y
    operator fun compareTo(o: Vec): Int = manhattan.compareTo(o.manhattan)
    val manhattan: Int get() = Math.abs(x) + Math.abs(y)
}

class Grid(private val cells: Array<IntArray>) {
    operator fun get(r: Int, c: Int): Int = cells[r][c]
    operator fun set(r: Int, c: Int, v: Int) {
        cells[r][c] = v
    }
    operator fun contains(v: Int): Boolean = cells.any { row -> v in row }
}

fun String.initials(): String = split(" ").filter { it.isNotEmpty() }.joinToString("") { it.take(1).uppercase() }

val String.vowelCount: Int get() = count { it in "aeiouAEIOU" }

fun Int.isPrime(): Boolean = this > 1 && (2..Math.sqrt(toDouble()).toInt()).none { this % it == 0 }

fun <T> MutableList<T>.swapFirstLast() {
    if (size >= 2) {
        val t = this[0]
        this[0] = this[lastIndex]
        this[lastIndex] = t
    }
}

fun main() {
    val a = Vec(3, -4)
    val b = Vec(1, 2)
    println(a + b)
    println(a - b * 2)
    println(-a)
    println(a[0] + a[1])
    println(a > b)
    println(if (a > b) a else b)
    println(a.manhattan)
    val g = Grid(arrayOf(intArrayOf(1, 2), intArrayOf(3, 4)))
    g[1, 0] = 9
    println(g[1, 0] + g[0, 1])
    println(9 in g)
    println(7 in g)
    println("ada lovelace grace hopper".initials())
    println("Programming Language".vowelCount)
    println((1..20).filter { it.isPrime() })
    val items = mutableListOf("x", "y", "z")
    items.swapFirstLast()
    println(items)
    println(2.isPrime() && !4.isPrime())
}
