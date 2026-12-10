// Labeled returns from lambdas and labeled loops: forEach with return@label, run with a label, nested searches.
data class Order(val id: Int, val lines: List<Int>)

fun findFirstBad(orders: List<Order>): Int? {
    orders.forEach { o ->
        o.lines.forEach { q ->
            if (q < 0) return@findFirstBad o.id
        }
    }
    return null
}

fun sumUntilNegative(xs: List<Int>): Int {
    var total = 0
    xs.forEach { x ->
        if (x < 0) return@forEach
        total += x
    }
    return total
}

fun classify(values: List<Int>): String {
    val label = run result@{
        for (v in values) {
            if (v > 100) return@result "big"
        }
        "small"
    }
    return "label=$label"
}

fun pairSearch(grid: List<List<Int>>, target: Int): Pair<Int, Int>? {
    var found: Pair<Int, Int>? = null
    outer@ for ((r, row) in grid.withIndex()) {
        for ((c, v) in row.withIndex()) {
            if (v == target) {
                found = r to c
                break@outer
            }
        }
    }
    return found
}

fun countSkips(words: List<String>): Int {
    var n = 0
    words@ for (w in words) {
        for (ch in w) {
            if (ch == '#') continue@words
        }
        n++
    }
    return n
}

inline fun <T> T.check(label: String, pred: (T) -> Boolean): T {
    println("$label:${pred(this)}")
    return this
}

fun main() {
    val orders = listOf(Order(1, listOf(2, 3)), Order(2, listOf(4, -1)), Order(3, listOf(-5)))
    println(findFirstBad(orders))
    println(findFirstBad(listOf(Order(9, listOf(1)))))

    println(sumUntilNegative(listOf(1, -2, 3, -4, 5)))
    println(classify(listOf(1, 2)))
    println(classify(listOf(1, 200, 3)))

    val grid = listOf(listOf(1, 2, 3), listOf(4, 5, 6), listOf(7, 8, 9))
    println(pairSearch(grid, 6))
    println(pairSearch(grid, 42))

    println(countSkips(listOf("ab", "c#d", "ef", "#", "gh")))

    val label = listOf(3, 4).map { n ->
        if (n == 3) return@map "three"
        "other$n"
    }
    println(label)

    val chained = 10.check("positive") { it > 0 }.check("even") { it % 2 == 0 }
    println(chained)

    var steps = 0
}
