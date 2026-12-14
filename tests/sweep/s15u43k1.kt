// `x in c.indices` and `x !in a.indices` on a Collection or an array: the RangeContainsLowering of kotlinc's `indices`.
class Board(private val cells: List<String>, private val rows: Array<IntArray>) {
    fun hasCell(i: Int): Boolean = i in cells.indices

    fun hasRow(r: Int): Boolean {
        if (r !in rows.indices) return false
        return rows[r].isNotEmpty()
    }

    fun count(k: Int): Int {
        var n = 0
        var j = k
        while (j in cells.indices) {
            n += cells[j].length
            j += 2
        }
        return n
    }
}

fun pick(xs: Collection<Int>, i: Int): Int = if (i in xs.indices) xs.elementAt(i) else -1

fun oddOut(a: Array<String>, i: Int): Boolean = i !in a.indices || a[i].isEmpty()

fun sumLoop(c: Collection<Int>): Int {
    var s = 0
    for (i in c.indices) s += i * 10
    return s
}

fun main() {
    val b = Board(listOf("ab", "", "xyz"), arrayOf(intArrayOf(1), intArrayOf()))
    println(b.hasCell(2))
    println(b.hasCell(3))
    println(b.hasRow(1))
    println(b.hasRow(-1))
    println(b.count(0))
    println(pick(listOf(5, 6, 7), 1))
    println(pick(setOf(5), 4))
    println(oddOut(arrayOf("a", ""), 1))
    println(oddOut(arrayOf("a"), 3))
    println(sumLoop(listOf(1, 2, 3)))
    val d = DoubleArray(2) { it * 1.5 }
    println(d.indices.last)
    println(0 in d.indices)
    println(!(5 in d.indices))
}
