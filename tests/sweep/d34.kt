// Long and Double boxing through generic folds, averages and comparisons on List<Long> and List<Double>.
@JvmInline
value class Micros(val us: Long)

fun <T> sumBy2(xs: List<T>, f: (T) -> Long): Long = xs.fold(0L) { acc, x -> acc + f(x) }

fun <T : Number> mean(xs: List<T>): Double? = if (xs.isEmpty()) null else xs.sumOf { it.toDouble() } / xs.size

fun <T> maxOrDefault(xs: List<T>, d: T, cmp: (T, T) -> Int): T = xs.fold(d) { best, x -> if (cmp(x, best) > 0) x else best }

fun scaleAll(xs: List<Double>, k: Double): List<Double> = xs.map { it * k }

fun roundTrip(x: Long): Long = x.toDouble().toLong()

fun <T : Comparable<T>> spread(xs: List<T>): Pair<T, T>? {
    if (xs.isEmpty()) return null
    return Pair(xs.min(), xs.max())
}

fun main() {
    val longs = listOf(4_000_000_000L, -7L, 12L)
    println(longs)
    println(sumBy2(longs) { it })
    println(sumBy2(longs) { it / 2 })
    println(mean(longs))
    println(mean(listOf(1, 2)))
    println(mean(emptyList<Long>()))
    println(maxOrDefault(longs, 0L) { a, b -> a.compareTo(b) })
    println(maxOrDefault(emptyList<Long>(), -1L) { a, b -> a.compareTo(b) })
    println(spread(longs))
    println(spread(listOf(2.5, -1.5, 0.0)))
    println(spread(listOf<Long>()))

    val micros = listOf(Micros(1_500L), Micros(250L))
    println(micros)
    println(sumBy2(micros) { it.us })
    println(micros.map { it.us.toDouble() / 1000.0 })
    println(micros.maxByOrNull { it.us })

    val doubles = listOf(0.1, 0.2, 0.3)
    println(doubles)
    println(doubles.sum())
    println(mean(doubles))
    println(scaleAll(doubles, 10.0))
    println(maxOrDefault(doubles, 0.0) { a, b -> a.compareTo(b) })
    println(maxOrDefault(listOf(-0.0, 0.0), 1.0) { a, b -> a.compareTo(b) })
    println(doubles.map { it.toBits() ushr 60 })
    println(Double.MAX_VALUE * 2)
    println(-1.0 / 0.0)
    println(0.0 / 0.0)
    println(1.0e-3)
    println(123456789.0)
    println(1e21)
    println(roundTrip(9_007_199_254_740_993L))
    println(roundTrip(-42L))
    println(listOf(1.5f, 2.25f).map { it.toDouble() })
    val pairs: List<Pair<Long, Double>> = longs.zip(doubles)
    println(pairs)
    println(pairs.sumOf { it.first.toDouble() * it.second })
    println(pairs.map { (l, d) -> l + d.toLong() })
    println(Long.MIN_VALUE.toDouble().toLong() == Long.MIN_VALUE)
}
