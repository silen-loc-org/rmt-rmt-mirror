// Lazy pipelines with asSequence and generateSequence: take, drop, takeWhile, windowed, and mapIndexed.
data class Reading(val sensor: String, val value: Double, val ok: Boolean)

fun readings(): List<Reading> = listOf(
    Reading("t1", 20.5, true),
    Reading("t1", 21.0, true),
    Reading("t2", -999.0, false),
    Reading("t2", 19.25, true),
    Reading("t3", 22.75, true),
    Reading("t1", 23.5, true),
    Reading("t3", 0.0, false)
)

fun collatz(start: Long): Sequence<Long> = generateSequence(start) { n ->
    when {
        n == 1L -> null
        n % 2 == 0L -> n / 2
        else -> 3 * n + 1
    }
}

fun primes(): Sequence<Int> = generateSequence(2) { it + 1 }.filter { n ->
    (2..Math.sqrt(n.toDouble()).toInt()).none { n % it == 0 }
}

fun movingAverage(xs: List<Double>, size: Int): List<Double> =
    xs.windowed(size) { w -> w.average() }

fun main() {
    val good = readings().asSequence().filter { it.ok }
    println(good.count())
    println(good.map { it.sensor }.distinct().toList())

    val averages = readings().asSequence()
        .filter { it.ok }
        .groupBy { it.sensor }
        .mapValues { (_, rs) -> rs.map { it.value }.average() }
    println(averages.toSortedMap().mapValues { "%.2f".format(it.value) })

    println(readings().asSequence().map { it.value }.takeWhile { it > 0 }.toList())
    println(readings().asSequence().drop(2).take(2).map { it.sensor }.toList())

    println(collatz(6).toList())
    println(collatz(27).count())
    println(collatz(27).maxOrNull())

    println(primes().take(10).toList())
    println(primes().drop(5).first())
    println(primes().takeWhile { it < 30 }.sum())

    println(movingAverage(listOf(1.0, 2.0, 3.0, 4.0, 5.0), 2))
    println(readings().mapIndexed { i, r -> "$i:${r.sensor}" }.take(3))

    val seq = sequenceOf(3, 1, 2).sorted().map { it * 100 }
    println(seq.toList())
    println(generateSequence(1) { it * 3 }.takeWhile { it < 100 }.last())
    println(listOf(1, 2, 3, 4).asSequence().windowed(3).map { it.sum() }.toList())
    println(readings().asSequence().any { !it.ok })
    println(readings().asSequence().all { it.value > -100 })
    println(generateSequence { 7 }.take(3).sum())
}
