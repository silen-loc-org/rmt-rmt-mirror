// A `break` or `continue` as the last statement of an `if` without `else` at the end of a `for` loop body over an
// Iterable (row 15u38x1c). kotlinc keeps the `goto` to the loop's end, rmt used to drop it.
fun findNull(items: List<Any?>): Any? {
    var found: Any? = null
    for (k in items) {
        if (k == null) {
            found = k
            break
        }
    }
    return found
}

fun breakOnly(items: List<Any?>): Any? {
    var found: Any? = null
    for (k in items) {
        if (k == null) break
    }
    return found
}

fun breakAfterStore(items: List<Any?>): Int {
    var c = 0
    for (k in items) {
        if (k == null) {
            c = 5
            break
        }
    }
    return c
}

fun breakAfterCount(items: List<Any?>): Int {
    var c = 0
    for (k in items) {
        c++
        if (k == null) {
            break
        }
    }
    return c
}

fun storeOnly(items: List<Any?>): Int {
    var c = 0
    for (k in items) {
        if (k == null) {
            c = 5
        }
    }
    return c
}

fun continueLast(items: List<Any?>): Int {
    var c = 0
    for (k in items) {
        if (k == null) {
            c++
            continue
        }
    }
    return c
}

fun setBreak(items: Set<Any?>): Any? {
    var found: Any? = null
    for (k in items) {
        if (k == null) {
            found = k
            break
        }
    }
    return found
}

fun arrayBreak(items: Array<Any?>): Int {
    var c = 0
    for (k in items) {
        if (k == null) break
    }
    return c
}

fun mapBreak(m: Map<String, Any?>): Any? {
    var found: Any? = null
    for ((k, v) in m) {
        if (v == null) {
            found = k
            break
        }
    }
    return found
}

fun nestedBreak(outer: List<List<Any?>>): Int {
    var c = 0
    for (row in outer) {
        for (k in row) {
            if (k == null) {
                c++
                break
            }
        }
    }
    return c
}

fun returnInside(items: List<Any?>): Any? {
    for (k in items) {
        if (k == null) return k
    }
    return 0
}

// Ranges, `while` loops and `when` keep their shapes (probe s2 and s3 of row 15u38x1c, identical before the fix).
fun rangeBreak(n: Int): Int {
    var f = 0
    for (i in 0..n) {
        if (i == 3) {
            f = i
            break
        }
    }
    return f
}

fun whileBreak(n: Int): Int {
    var i = 0
    while (i < n) {
        i++
        if (i == 2) {
            break
        }
    }
    return i
}

fun whenBreak(items: List<Any?>): Any? {
    var f: Any? = null
    for (k in items) {
        when (k) {
            null -> {
                f = k
                break
            }
        }
    }
    return f
}

fun main() {
    println(findNull(listOf(1, null, 2)))
    println(breakOnly(listOf(1, null)))
    println(breakAfterStore(listOf(1, null)))
    println(breakAfterCount(listOf(1, null)))
    println(storeOnly(listOf(1, null)))
    println(continueLast(listOf(1, null)))
    println(setBreak(setOf(1, null)))
    println(arrayBreak(arrayOf<Any?>(1, null)))
    println(mapBreak(mapOf("a" to null)))
    println(nestedBreak(listOf(listOf(1, null))))
    println(returnInside(listOf(1, null)))
    println(rangeBreak(5))
    println(whileBreak(5))
    println(whenBreak(listOf(1, null)))
}
