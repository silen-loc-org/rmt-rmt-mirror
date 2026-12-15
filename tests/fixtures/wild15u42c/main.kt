class Matrix(val rows: List<IntArray>) {
    fun total(): Int = rows.sumOf { it.size }
}

class Grid(val cells: List<Array<String>>, val tags: MutableList<DoubleArray>)

fun sumAll(xs: List<LongArray>): Long = xs.sumOf { it.size.toLong() }

fun main() {
    val rows = ArrayList<IntArray>()
    rows.add(intArrayOf(1, 2))
    rows.add(intArrayOf(3))
    val m = Matrix(rows)
    println(m.total())
    println(sumAll(listOf(longArrayOf(1L))))
}
