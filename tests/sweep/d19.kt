// generateSequence over a value class and a generic step function, with take, takeWhile and zip.
@JvmInline
value class Step(val n: Int)

fun collatz(start: Long): Sequence<Long> = generateSequence(start) { x ->
    when {
        x == 1L -> null
        x % 2 == 0L -> x / 2
        else -> 3 * x + 1
    }
}

fun <T> iterateWhile(seed: T, keep: (T) -> Boolean, next: (T) -> T): List<T> =
    generateSequence(seed) { prev -> next(prev).takeIf(keep) }.toList()

fun powers(base: Int): Sequence<Int> = generateSequence(1) { it * base }

fun fibs(): Sequence<Long> {
    var a = 0L
    var b = 1L
    return generateSequence {
        val out = a
        a = b
        b += out
        out
    }
}

fun main() {
    println(collatz(6L).toList())
    println(collatz(27L).count())
    println(collatz(7L).maxOrNull())
    println(collatz(1L).toList())
    println(iterateWhile(Step(1), { it.n < 40 }) { Step(it.n * 3) })
    println(iterateWhile("a", { it.length <= 3 }) { it + "b" })
    println(iterateWhile(10.0, { it > 0.5 }) { it / 2 })
    println(powers(3).take(5).toList())
    println(powers(2).takeWhile { it < 100 }.map { Step(it) }.toList())
    println(powers(10).drop(2).first())
    println(fibs().take(12).toList())
    println(fibs().filter { it % 2 == 0L }.take(4).toList())
    println(fibs().zip(powers(2).map { it.toLong() }).take(4).toList())
    val steps = generateSequence(Step(0)) { if (it.n >= 4) null else Step(it.n + 1) }
    println(steps.toList())
    println(steps.map { it.n * it.n }.sum())
    println(steps.last())
    println(steps.elementAtOrNull(9))
    val names = generateSequence("root") { if (it.length > 6) null else "$it/x" }
    println(names.toList())
    println(names.joinToString(separator = " | ") { it.takeLast(3) })
    val chars = generateSequence('a') { c -> if (c < 'e') c + 1 else null }
    println(chars.toList())
    println(chars.map { it.code }.toList())
    val nullsAfterOne = generateSequence(1.5) { x -> if (x > 10.0) null else x * 2 }
    println(nullsAfterOne.toList())
    val flags = generateSequence(true) { !it }.take(3).toList()
    println(flags)
    val withNulls = generateSequence(Step(3)) { null }
    println(withNulls.toList())
    println(withNulls.firstOrNull())
    val windows = powers(2).windowed(3).take(2).toList()
    println(windows)
    println(powers(5).chunked(2).first())
}
