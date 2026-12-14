fun inList(xs: List<Int>, i: Int): Boolean = i in xs.indices

fun notInList(xs: List<String>, i: Int): Boolean = i !in xs.indices

fun inArr(a: IntArray, i: Int): Boolean = i in a.indices

fun notInArr(a: Array<String>, i: Int): Boolean = i !in a.indices

fun condCollection(xs: Collection<Int>, i: Int): String {
    if (i in xs.indices) return "in"
    return "out"
}

fun condNotArr(a: DoubleArray, i: Int): Int {
    if (i !in a.indices) return -1
    return 1
}

fun walk(grid: Array<IntArray>, r: Int): Int {
    var n = 0
    for (k in 0 until 3) {
        if (k !in grid.indices) continue
        n += grid[k].size
    }
    return n + r
}

fun computedIn(xs: List<Int>, a: Int): Boolean = (a + 1) in xs.indices

fun computedNotIn(grid: Array<IntArray>, a: Int): String {
    if (a * 2 !in grid.indices) return "out"
    return "in"
}

fun main() {
    println(computedIn(listOf(1, 2), 0))
    println(computedNotIn(arrayOf(intArrayOf(1)), 3))
    val xs = listOf(1, 2, 3)
    println(inList(xs, 2))
    println(notInList(listOf("a"), 1))
    println(inArr(intArrayOf(1), 0))
    println(notInArr(arrayOf("x", "y"), -1))
    println(condCollection(xs, 3))
    println(condNotArr(doubleArrayOf(1.0), 0))
    println(walk(arrayOf(intArrayOf(1), intArrayOf(2, 3)), 4))
}
