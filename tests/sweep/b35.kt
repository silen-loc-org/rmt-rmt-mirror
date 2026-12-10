// Nested loops with labeled break and continue, a while loop with a do-while tail, and a grid search.
fun firstPairSumTo(xs: IntArray, target: Int): Pair<Int, Int>? {
    var result: Pair<Int, Int>? = null
    search@ for (i in xs.indices) {
        for (j in i + 1 until xs.size) {
            when {
                xs[i] + xs[j] == target -> {
                    result = i to j
                    break@search
                }
                xs[i] + xs[j] > target * 2 -> continue@search
            }
        }
    }
    return result
}

fun countPrimesBelow(n: Int): Int {
    var count = 0
    candidates@ for (c in 2 until n) {
        var d = 2
        while (d * d <= c) {
            if (c % d == 0) continue@candidates
            d++
        }
        count++
    }
    return count
}

fun floodCount(grid: Array<CharArray>, sr: Int, sc: Int): Int {
    val seen = Array(grid.size) { BooleanArray(grid[0].size) }
    val stack = ArrayDeque<Pair<Int, Int>>()
    stack.addLast(sr to sc)
    var n = 0
    while (stack.isNotEmpty()) {
        val (r, c) = stack.removeLast()
        if (r !in grid.indices || c !in grid[0].indices) continue
        if (seen[r][c] || grid[r][c] != '.') continue
        seen[r][c] = true
        n++
        stack.addLast(r + 1 to c)
        stack.addLast(r - 1 to c)
        stack.addLast(r to c + 1)
        stack.addLast(r to c - 1)
    }
    return n
}

fun main() {
    println(firstPairSumTo(intArrayOf(3, 8, 12, 5, 9), 14))
    println(firstPairSumTo(intArrayOf(1, 2), 10))

    println(countPrimesBelow(30))
    println(countPrimesBelow(2))

    val map = arrayOf(
        "..#..".toCharArray(),
        ".##..".toCharArray(),
        "#...#".toCharArray(),
        "..#..".toCharArray()
    )
    println(floodCount(map, 0, 0))
    println(floodCount(map, 0, 3))
    println(floodCount(map, 1, 0))

    var n = 0
    var log = ""
    outer@ while (true) {
        n++
        var k = 0
        do {
            k++
            if (k == 2 && n % 2 == 0) continue@outer
            log += "$n$k "
        } while (k < 3)
        if (n >= 3) break@outer
    }
    println(log.trim())
    println("n=$n")

    var total = 0
}
