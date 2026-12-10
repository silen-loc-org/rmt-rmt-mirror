// Row 15u36aa: a `for` loop over an `Array<IntArray>` (an array of arrays) reads the length of the array cast to
// `Object[]` in the loop's header (`aload; checkcast [Object; arraylength`), and its elements with `aaload` without a
// cast; `.size` and `.indices` of such an array are cast the same way. `Array<String>` and `IntArray` are not cast.
// Derived from kotlinc output.
fun total(grid: Array<IntArray>): Int {
    var total = 0
    for (row in grid) {
        total += row.size
    }
    return total
}

fun nested(grid: Array<IntArray>): Int {
    var total = 0
    for (row in grid) {
        for (v in row) total += v
    }
    return total
}

fun byIndex(grid: Array<IntArray>): Int {
    var total = 0
    for (i in grid.indices) total += grid[i].size
    return total + grid.size
}

fun words(grid: Array<String>): Int {
    var total = 0
    for (row in grid) total += row.length
    return total
}

fun main() {
    val g = arrayOf(intArrayOf(1, 2), intArrayOf(3))
    println(total(g))
    println(nested(g))
    println(byIndex(g))
    println(words(arrayOf("ab", "c")))
}
