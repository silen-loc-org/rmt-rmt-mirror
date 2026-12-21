fun findPair(target: Int, xs: IntArray): Pair<Int, Int>? {
    var found: Pair<Int, Int>? = null
    repeat(xs.size) { i ->
        if (found != null) return@repeat
        for (j in i + 1 until xs.size) {
            if (xs[i] + xs[j] == target) {
                found = i to j
                return@repeat
            }
        }
    }
    return found
}

fun firstRunLength(xs: List<Int>, value: Int): Int {
    var best = 0
    var cur = 0
    xs.forEach { x ->
        if (x == value) {
            cur++
            if (cur > best) best = cur
        } else {
            cur = 0
        }
    }
    return best
}

fun collatzSteps(start: Long): Int {
    var n = start
    var steps = 0
    run loop@{
        repeat(1000) {
            if (n == 1L) return@loop
            n = if (n % 2 == 0L) n / 2 else 3 * n + 1
            steps++
        }
    }
    return steps
}

fun table(rows: Int, cols: Int): List<String> {
    val out = ArrayList<String>()
    repeat(rows) { r ->
        val line = (1..cols).joinToString(" ") { c -> (r * c).toString().padStart(3) }
        out += line
    }
    return out
}

fun main() {
    println(findPair(10, intArrayOf(1, 9, 4, 6, 5, 5)))
    println(findPair(100, intArrayOf(1, 2)))

    println(firstRunLength(listOf(1, 2, 2, 2, 3, 2, 2), 2))

    println(collatzSteps(27))
    println(collatzSteps(1))

    for (line in table(4, 5)) println(line)

    val countdown = (10 downTo 1 step 3).toList()
    val half = (0..20 step 5).toList()
    val u = (0 until 7).reversed()
    val halfOpen = (1..<5).toList()
    val letters = ('a'..<'e').joinToString("")
    val lenSum = (1..10).sumOf { it * it }
    println("$countdown $half $u")
    println("$halfOpen $letters $lenSum")
    println((5 downTo 5).toList() + (3 until 3).toList())
    println((1..10 step 4).last() to (10 downTo 0 step 5).toList())
    println(('a'..'e' step 2).toList())
    println(0.rangeUntil(3).toList())

    val hits = mutableListOf<Int>()
    for (i in 20 downTo 0 step 7) {
        if (i % 2 == 1) continue
        hits += i
    }
    println(hits)

    println("%-8s|%6.2f|%05d".format("abc", 3.14159, 42))
    println("%x %o %X".format(255, 8, 48879))
    println("[%3d] [%-3d] [%+d]".format(7, 7, 7))
    println(String.format("%s=%s", "k", listOf(1, 2)))
    println("pad".padStart(6, '*') + "|" + "pad".padEnd(6, '.') + "|")
    println(12.toString().padStart(5, '0') + " " + (-3).toString().padStart(4))
    println("%.1f%%".format(99.44))

    var total = 0
    repeat(3) { outer ->
        repeat(3) { inner ->
            if (inner > outer) return@repeat
            total += outer * 10 + inner
        }
    }
    println("total=$total")

    val labelled = run search@{
        for (i in 1..5) {
            for (j in 1..5) {
                if (i * j == 12) return@search "$i*$j"
            }
        }
        "none"
    }
    println(labelled)
}
