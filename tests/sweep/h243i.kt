fun findPair(grid: Array<IntArray>, target: Int): String {
    var found = "none"
    outer@ for (r in grid.indices) {
        for (c in grid[r].indices) {
            if (grid[r][c] < 0) continue@outer
            if (grid[r][c] == target) {
                found = "($r,$c)"
                break@outer
            }
        }
    }
    return found
}

fun firstNegativeRow(grid: Array<IntArray>): Int {
    grid.forEachIndexed { r, row ->
        if (row.any { it < 0 }) return r
    }
    return -1
}

fun countSkipping(limit: Int): Int {
    var count = 0
    loop@ for (i in 1..limit) {
        var j = 0
        while (true) {
            j++
            if (j > i) continue@loop
            if ((i + j) % 7 == 0) break
            count++
        }
    }
    return count
}

fun sumUntil(values: List<Int>, stop: Int): Int = run {
    var s = 0
    for (v in values) {
        if (v == stop) return@run s
        s += v
    }
    s * -1
}

class ParseError(val pos: Int, msg: String) : Exception(msg)
class EmptyInput : RuntimeException("empty")

fun parseDigits(s: String): Int {
    if (s.isEmpty()) throw EmptyInput()
    var acc = 0
    for ((i, ch) in s.withIndex()) {
        if (ch !in '0'..'9') throw ParseError(i, "bad char '$ch'")
        acc = acc * 10 + (ch - '0')
    }
    return acc
}

fun safeParse(s: String, log: StringBuilder): Int {
    try {
        log.append("try;")
        return parseDigits(s)
    } catch (e: ParseError) {
        log.append("parse@${e.pos};")
        return -1
    } catch (e: RuntimeException) {
        log.append("runtime:${e.message};")
        return -2
    } finally {
        log.append("finally;")
    }
}

fun finallyOverrides(): Int {
    try {
        return 1
    } finally {
        println("cleanup runs before return")
    }
}

class Resource(val name: String) : AutoCloseable {
    init {
        println("open $name")
    }
    override fun close() {
        println("close $name")
    }
}

fun useBoth(fail: Boolean): String {
    Resource("a").use { a ->
        Resource("b").use { b ->
            if (fail) throw IllegalStateException("boom in ${a.name}${b.name}")
            return "ok ${a.name}${b.name}"
        }
    }
}

fun main() {
    val grid = arrayOf(intArrayOf(1, 2, 3), intArrayOf(-1, 9, 4), intArrayOf(5, 9, 6))
    println(findPair(grid, 9))
    println(findPair(grid, 6))
    println(firstNegativeRow(grid))
    println(countSkipping(10))
    println(sumUntil(listOf(1, 2, 3, 4), 3))
    println(sumUntil(listOf(1, 2), 9))

    val log = StringBuilder()
    println(safeParse("123", log))
    println(safeParse("12x", log))
    println(safeParse("", log))
    println(log)
    println(finallyOverrides())
    println(useBoth(false))
    try {
        println(useBoth(true))
    } catch (e: IllegalStateException) {
        println("caught ${e.message}")
    }
    var attempts = 0
    val result = run {
        while (true) {
            attempts++
            try {
                if (attempts < 3) throw ParseError(attempts, "retry")
                break
            } catch (e: ParseError) {
                println("retry after ${e.message} at ${e.pos}")
            }
        }
        "done after $attempts"
    }
    println(result)
}
