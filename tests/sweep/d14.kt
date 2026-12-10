// List<Int?> operations: nullable elements in sums, sorting, grouping and running totals.
fun parseCells(row: String): List<Int?> = row.split(',').map { it.trim().toIntOrNull() }

fun columnTotals(rows: List<List<Int?>>): List<Int> {
    val width = rows.maxOf { it.size }
    return (0 until width).map { col -> rows.sumOf { r -> r.getOrNull(col) ?: 0 } }
}

fun runningTotal(xs: List<Int?>): List<Int?> {
    var acc: Int? = 0
    return xs.map { x ->
        acc = if (x == null) null else acc?.plus(x)
        acc
    }
}

fun firstGap(xs: List<Int?>): Int? = xs.indexOfFirst { it == null }.takeIf { it >= 0 }

fun median(xs: List<Int?>): Double? {
    val known = xs.filterNotNull().sorted()
    if (known.isEmpty()) return null
    val mid = known.size / 2
    return if (known.size % 2 == 0) (known[mid - 1] + known[mid]) / 2.0 else known[mid].toDouble()
}

fun main() {
    val rows = listOf(parseCells("1, 2, x"), parseCells("4,,6"), parseCells("7, 8"))
    println(rows)
    println(columnTotals(rows))
    val flat: List<Int?> = rows.flatten()
    println(flat)
    println(flat.filterNotNull().sum())
    println(flat.count { it == null })
    println(flat.sortedWith(compareBy<Int?> { it == null }.thenBy { it }))
    println(flat.sortedBy { it ?: Int.MIN_VALUE })
    println(flat.sortedWith(nullsLast()))
    println(runningTotal(listOf(1, 2, null, 4)))
    println(runningTotal(listOf(5, 5)))
    println(firstGap(flat))
    println(firstGap(listOf(1, 2)))
    println(median(flat))
    println(median(listOf(null, null)))
    println(median(listOf(3, 1, 2, 10)))
    val grouped = flat.groupBy { if (it == null) "missing" else if (it % 2 == 0) "even" else "odd" }
    println(grouped)
    println(flat.toSet().size)
    println(flat.distinct())
    println(flat.withIndex().filter { it.value == null }.map { it.index })
    println(flat.zipWithNext { a, b -> if (a != null && b != null) b - a else null })
    val boxed: List<Int?> = listOf(127, 128, -128, -129, null)
    println(boxed)
    println(boxed.map { it?.toLong() })
    println(boxed.filter { it != null && it in -128..127 })
    println(boxed.map { it == 128 })
    println(boxed.contains(null))
    println(boxed.indexOf(128))
    println(boxed.reversed().take(2))
    println(listOf<Int?>(null, null).all { it == null })
    println(listOf<Int?>().any { it != null })
    val maybeMax: Int? = flat.maxByOrNull { it ?: -1 }
    println(maybeMax)
    println(flat.fold(0) { acc, x -> acc + (x ?: 100) })
    println(flat.joinToString(prefix = "[", postfix = "]") { it?.let { v -> "v$v" } ?: "-" })
    val asArray: Array<Int?> = flat.toTypedArray()
    println(asArray.size)
    println(asArray.contentToString())
    println(asArray.filterNotNull().reversed())
}
