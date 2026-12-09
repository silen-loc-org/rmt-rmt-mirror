// return from an enclosing function out of nested forEach lambdas; labelled return from run; labelled break out of an
// outer for loop; a run block with continue and break in its own loop.
fun findPair(xs: List<Int>, sum: Int): Pair<Int, Int>? {
    xs.forEach { a ->
        xs.forEach { b ->
            if (a < b && a + b == sum) return Pair(a, b)
        }
    }
    return null
}

fun labelRun(n: Int): String {
    val r = run label@{
        if (n < 0) return@label "neg"
        if (n == 0) return@label "zero"
        "pos$n"
    }
    return r + "!"
}

fun search(rows: List<List<Int>>): Int {
    var found = -1
    rows@ for (r in rows.indices) {
        for (c in rows[r].indices) {
            if (rows[r][c] == 0) {
                found = r * 10 + c
                break@rows
            }
        }
    }
    return found
}

fun main() {
    println(findPair(listOf(1, 4, 6, 9), 10))
    println(findPair(listOf(1, 2), 100))
    println(labelRun(-3))
    println(labelRun(0))
    println(labelRun(8))
    println(search(listOf(listOf(3, 1), listOf(4, 0, 0), listOf(0))))
    println(search(listOf(listOf(5))))
    val total = run {
        var s = 0
        for (i in 1..10) {
            if (i % 3 == 0) continue
            if (i > 8) break
            s += i
        }
        s
    }
    println(total)
}
