class Grid(val rows: List<IntArray>) {
    fun sameShape(other: Any?) = other is Grid && rows[0].size == other.rows[0].size
    fun cell(other: Any?): Int = if (other is Grid) other.rows[0][1] else -1
}

fun direct(g: Grid): Int = g.rows[0].size

fun element(l: List<IntArray>): Int = l[0][1]

fun strings(l: List<Array<String>>): Int = l[0].size

fun local(l: List<IntArray>): Int {
    val r = l[0]
    return r.size
}

fun nested(l: List<Array<IntArray>>): Int = l[0].size

fun main() {
    val a = Grid(listOf(intArrayOf(1, 2, 3)))
    val b = Grid(listOf(intArrayOf(4, 5)))
    println(a.sameShape(b))
    println(a.sameShape("x"))
    println(a.cell(b))
    println(direct(a))
    println(element(listOf(intArrayOf(7, 8, 9))))
    println(strings(listOf(arrayOf("a", "b"))))
    println(local(listOf(intArrayOf(1))))
    println(nested(listOf(arrayOf(intArrayOf(1, 2)))))
}
