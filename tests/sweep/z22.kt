// break and continue out of try-finally in nested labelled loops; a while loop whose break happens in the try with the
// increment in finally; a for loop with continue in try and a finally that adds to a local.
fun scan(grid: Array<IntArray>): Long {
    var total = 0L
    outer@ for (row in grid) {
        for (v in row) {
            try {
                if (v < 0) continue@outer
                if (v == 99) break@outer
                if (v % 2 == 0) continue
                total += v.toLong() * 1000L
            } finally {
                total += 1L
            }
        }
    }
    return total
}

fun firstBig(xs: IntArray): Int {
    var i = 0
    while (i < xs.size) {
        try {
            if (xs[i] > 10) break
        } finally {
            i++
        }
    }
    return i
}

fun main() {
    val g = arrayOf(intArrayOf(1, 2, 3), intArrayOf(-1, 5), intArrayOf(7, 99, 8), intArrayOf(9))
    println(scan(g))
    println(firstBig(intArrayOf(3, 4, 12, 5)))
    println(firstBig(intArrayOf(1)))
    var hits = 0
    for (k in 0 until 4) {
        try {
            if (k == 1) continue
            hits += k
        } finally {
            hits += 100
        }
    }
    println(hits)
}
