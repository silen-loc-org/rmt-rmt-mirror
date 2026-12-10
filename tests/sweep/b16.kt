// Long and Double math: overflow, integer division, rounding, Math functions, and NaN and infinity checks.
const val MILLIS_PER_DAY = 86_400_000L

fun mean(xs: DoubleArray): Double = if (xs.isEmpty()) Double.NaN else xs.sum() / xs.size

fun stddev(xs: DoubleArray): Double {
    val m = mean(xs)
    if (m.isNaN()) return m
    var acc = 0.0
    for (x in xs) acc += (x - m) * (x - m)
    return Math.sqrt(acc / xs.size)
}

fun daysBetween(startMs: Long, endMs: Long): Long = (endMs - startMs) / MILLIS_PER_DAY

fun roundTo(x: Double, places: Int): Double {
    var f = 1.0
    repeat(places) { f *= 10.0 }
    return Math.round(x * f) / f
}

fun factorialLong(n: Int): Long {
    var r = 1L
    for (i in 2..n) r *= i.toLong()
    return r
}

fun powMod(base: Long, exp: Long, mod: Long): Long {
    var result = 1L
    var b = base % mod
    var e = exp
    while (e > 0) {
        if (e and 1L == 1L) result = result * b % mod
        b = b * b % mod
        e = e shr 1
    }
    return result
}

fun main() {
    println(daysBetween(0L, 3 * MILLIS_PER_DAY + 5000L))
    println(daysBetween(MILLIS_PER_DAY * 10, MILLIS_PER_DAY * 2))

    val samples = doubleArrayOf(2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0)
    println(mean(samples))
    println(stddev(samples))
    println(mean(DoubleArray(0)).isNaN())
    println(roundTo(Math.PI, 3))
    println(roundTo(-2.5, 0))

    println(factorialLong(20))
    println(factorialLong(21))
    println(powMod(2L, 62L, 1_000_000_007L))
    println(powMod(3L, 200L, 13L))

    println(7 / 2 to 7 % 2)
    println(-7 / 2 to -7 % 2)
    println(-7L / 2L)
    println(7.0 / 2)
    println(1.0 / 0.0)
    println(-1.0 / 0.0)
    println((0.0 / 0.0).isNaN())
    println(Double.MAX_VALUE > 1e308)
    println(Long.MAX_VALUE + 1 == Long.MIN_VALUE)
    println(Math.floorMod(-7, 3))
    println(Math.abs(-9L))
    println(Math.pow(2.0, 10.0).toInt())
    println(Math.hypot(3.0, 4.0))
    println(Math.ceil(-0.5))
    println(3.99.toInt() + (-3.99).toInt())
    println(2.5.toLong() * 4L)
    println(1e-3 * 1000 == 1.0)
    println(maxOf(0.1 + 0.2, 0.3))
    println(listOf(1L, 2L, 3L).sum() / 2.0)
    println(Long.MIN_VALUE.toDouble() < 0)
}
