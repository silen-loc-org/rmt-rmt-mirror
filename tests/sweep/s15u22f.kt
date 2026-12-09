fun noValue(n: Int): Int {
    try {
        if (n > 0) return 1
        println("body")
    } finally {
        println("fin")
    }
    return 2
}

fun withValue(n: Int): Int {
    try {
        if (n > 0) return n * 2
        println("body")
    } finally {
        println("fin")
    }
    return 3
}

fun fromCatch(s: String): Int {
    try {
        return s.toInt()
    } catch (e: NumberFormatException) {
        println("bad")
        return -1
    } finally {
        println("fin")
    }
}

fun loopJumps(xs: IntArray): Int {
    var total = 0
    for (x in xs) {
        try {
            if (x == 0) continue
            if (x > 5) break
            total += x
        } finally {
            println("f$x")
        }
    }
    return total
}

fun nested(a: Int): Int {
    try {
        try {
            if (a > 1) return 10
        } finally {
            println("in")
        }
        if (a > 0) return 20
    } finally {
        println("out")
    }
    return 30
}

fun catchInFinally(a: Int): Int {
    try {
        try {
            if (a > 1) throw RuntimeException("x")
            println("ok")
        } catch (e: RuntimeException) {
            return 5
        }
        return 6
    } finally {
        println("fin")
    }
}

fun nestedLoops(xs: IntArray): Int {
    var total = 0
    for (x in xs) {
        for (y in xs) {
            try {
                if (y == x) continue
                if (y > 7) break
                total += y
            } finally {
                println("f")
            }
        }
    }
    return total
}

fun whileBreak(limit: Int): Int {
    var i = 0
    while (true) {
        try {
            i++
            if (i >= limit) break
        } finally {
            println("w$i")
        }
    }
    return i
}

fun finallyThrows(n: Int): Int {
    try {
        if (n > 0) return n
    } finally {
        println("last")
    }
    return 0
}

fun main() {
    println(noValue(1))
    println(noValue(0))
    println(withValue(4))
    println(withValue(0))
    println(fromCatch("4"))
    println(fromCatch("x"))
    println(loopJumps(intArrayOf(1, 0, 2, 9, 3)))
    println(nested(2))
    println(nested(1))
    println(nested(0))
    println(catchInFinally(2))
    println(catchInFinally(0))
    println(nestedLoops(intArrayOf(1, 2, 9)))
    println(whileBreak(2))
    println(finallyThrows(3))
    println(finallyThrows(-1))
}
