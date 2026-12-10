// Generic tuples of primitives: Pair<Int, Char>, Triple<Long, Double, Boolean>, and their boxing.
data class Reading(val sensor: Char, val value: Double, val ok: Boolean)

fun <A, B> zipWithIndex(xs: List<A>, f: (Int, A) -> B): List<B> = xs.mapIndexed(f)

fun summarizeTriples(ts: List<Triple<Long, Double, Boolean>>): Triple<Long, Double, Int> {
    var total = 0L
    var sum = 0.0
    var good = 0
    for ((a, b, c) in ts) {
        total += a
        sum += b
        if (c) good++
    }
    return Triple(total, sum, good)
}

fun <T> swapIfNeeded(p: Pair<T, T>, swap: Boolean): Pair<T, T> = if (swap) Pair(p.second, p.first) else p

fun parseReading(s: String): Triple<Long, Double, Boolean>? {
    val parts = s.split(':')
    if (parts.size != 3) return null
    val a = parts[0].toLongOrNull() ?: return null
    val b = parts[1].toDoubleOrNull() ?: return null
    return Triple(a, b, parts[2] == "y")
}

fun main() {
    val codes: List<Pair<Int, Char>> = listOf(1 to 'a', 2 to 'b', 3 to 'z')
    println(codes)
    println(codes.map { it.first * 10 + it.second.code })
    println(codes.maxByOrNull { it.second })
    println(swapIfNeeded(1 to 2, true))
    println(swapIfNeeded('x' to 'y', false))
    println(swapIfNeeded(2.0 to 0.5, true))
    val (n, c) = codes.last()
    println("$n$c")

    val parsed = listOf("10:1.5:y", "x:1:n", "7:-2.25:n", "9:0.0:y", "bad")
        .map { parseReading(it) }
    println(parsed)
    val good = parsed.filterNotNull()
    println(good.size)
    println(summarizeTriples(good))
    println(summarizeTriples(emptyList()))
    println(good.map { it.second })
    println(good.map { it.third })
    println(good.sortedBy { it.second }.map { it.first })

    val readings = listOf(Reading('t', 21.5, true), Reading('h', 48.0, false), Reading('p', 1013.25, true))
    println(readings)
    println(readings.zip(good) { r, t -> Pair(r.sensor, t.first) })
    println(zipWithIndex(readings) { i, r -> "$i${r.sensor}" })
    println(zipWithIndex(listOf(true, false)) { i, b -> i to b })
    println(zipWithIndex(listOf(1.5, 2.5)) { i, d -> Triple(i, d, d > 2.0) })
    val lookup = readings.associate { it.sensor to Pair(it.value, it.ok) }
    println(lookup)
    println(lookup['h']?.first)
    println(lookup['q'])
    val longPairs = listOf(Pair(1L, 2.0), Pair(3L, 4.5))
    println(longPairs.sumOf { it.first * it.second.toInt() })
    println(longPairs.map { it.second })
    val flags = listOf(Triple(true, 'y', 1.0f), Triple(false, 'n', 2.0f))
    println(flags)
    println(flags.map { it.first && it.second == 'y' })
    println(flags.map { it.third.toDouble() })
    println(Pair(0.1 + 0.2, 'd'))
    println(Triple(Long.MIN_VALUE, Double.NaN, false))
}
