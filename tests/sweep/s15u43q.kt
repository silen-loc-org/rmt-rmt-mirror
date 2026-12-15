// `finally` blocks of one `++`/`--` statement, inside and outside a loop, with breaks and continues.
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

fun countDown(n: Int): Int {
    var k = n
    var steps = 0
    while (k > 0) {
        try {
            steps += k
            if (steps > 20) break
        } finally {
            --k
        }
    }
    return steps * 100 + k
}

fun prefixOnly(xs: IntArray): Int {
    var i = 0
    try {
        i = xs[0]
    } finally {
        ++i
    }
    return i
}

fun postfixOnly(xs: IntArray): Int {
    var i = 0
    try {
        i = xs[0] * 2
    } finally {
        i++
    }
    return i
}

fun main() {
    println(firstBig(intArrayOf(3, 4, 12, 5)))
    println(firstBig(intArrayOf(1)))
    println(countDown(3))
    println(countDown(9))
    println(prefixOnly(intArrayOf(7)))
    println(postfixOnly(intArrayOf(7)))
}
