class Grid(val cells: Array<IntArray>) {
    fun contains(v: Int): Boolean = cells.any { row -> v in row }
}

fun main() {
    val g = Grid(arrayOf(intArrayOf(1, 2), intArrayOf(3)))
    println(g.contains(3))
    println(g.contains(9))
}
