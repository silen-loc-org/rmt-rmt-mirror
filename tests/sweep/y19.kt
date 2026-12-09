// Labels: return@label from lambdas, break and continue to an outer loop, labeled this.
fun firstPairSumming(target: Int, nums: List<Int>): String {
    outer@ for (a in nums) {
        for (b in nums) {
            if (a == b) continue
            if (a + b == target) return "$a+$b"
            if (a + b > 100) break@outer
        }
    }
    return "none"
}

fun findNegative(rows: List<List<Int>>): Pair<Int, Int>? {
    rows.forEachIndexed rowLoop@{ r, row ->
        row.forEachIndexed { c, v ->
            if (v < 0) return Pair(r, c)
            if (v == 0) return@rowLoop
        }
    }
    return null
}

class Tree(val label: String) {
    fun walk(depth: Int): String = buildString {
        this@Tree.label.let { append(it) }
        append(":" + depth)
    }
}

fun main() {
    println(firstPairSumming(7, listOf(1, 2, 3, 4, 5)))
    println(firstPairSumming(99, listOf(1, 2)))
    println(findNegative(listOf(listOf(1, 0, -1), listOf(2, -3))))
    println(findNegative(listOf(listOf(4, 0, -9), listOf(5))))
    println(findNegative(listOf(listOf(1))))
    var found = 0
    loop@ while (true) {
        found++
        when {
            found < 3 -> continue@loop
            else -> break@loop
        }
    }
    println(found)
    val grid = listOf(listOf('a', 'b'), listOf('c', 'd'))
    var visited = 0
    rows@ for (row in grid) {
        for (ch in row) {
            visited++
            if (ch == 'b') continue@rows
            if (ch == 'c') break@rows
        }
    }
    println(visited)
    println(Tree("root").walk(2))
    val r = run lbl@{
        listOf(3, 4, 5).map { if (it == 4) return@lbl "hit $it"; it }
        "miss"
    }
    println(r)
}
