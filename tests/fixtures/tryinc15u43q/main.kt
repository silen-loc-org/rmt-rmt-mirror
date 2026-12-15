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

fun prefixFinally(xs: IntArray): Int {
    var i = 0
    try {
        i = xs[0]
    } finally {
        ++i
    }
    return i
}

fun statementsFinally(xs: IntArray): Int {
    var i = 0
    try {
        i = xs[0]
    } finally {
        println("x")
        i++
    }
    return i
}

fun main() {
    println(firstBig(intArrayOf(3, 4, 12, 5)))
    println(firstBig(intArrayOf(1)))
    println(prefixFinally(intArrayOf(1)))
    println(statementsFinally(intArrayOf(1)))
}
