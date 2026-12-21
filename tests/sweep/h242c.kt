fun collatz(start: Long): Sequence<Long> = generateSequence(start) { n ->
    when {
        n == 1L -> null
        n % 2L == 0L -> n / 2
        else -> 3 * n + 1
    }
}

fun primes(): Sequence<Int> = sequence {
    var candidate = 2
    while (true) {
        if ((2 until candidate).none { candidate % it == 0 }) yield(candidate)
        candidate++
    }
}

fun fibs(): Sequence<Long> = sequence {
    var a = 0L
    var b = 1L
    while (true) {
        yield(a)
        val next = a + b
        a = b
        b = next
    }
}

class Ticker(private val label: String) {
    fun ticks(n: Int): Sequence<String> = sequence {
        for (i in 1..n) {
            yield("$label#$i")
        }
        yield("$label done")
    }
}

fun main() {
    println("collatz 6: " + collatz(6).toList())
    println("collatz steps 27: " + collatz(27).count())
    println("primes: " + primes().take(10).toList())
    println("odd squares: " + generateSequence(1) { it + 1 }.map { it * it }.filter { it % 2 == 1 }.take(5).toList())
    println("fib evens: " + fibs().filter { it % 2 == 0L }.take(6).joinToString(","))
    println("first > 1000: " + fibs().first { it > 1000 })

    val words = listOf("alpha", "beta", "gamma", "delta")
    println("lengths: " + words.asSequence().map { it.length }.sum())
    println("any long: " + words.asSequence().any { it.length > 5 })
    println("drop: " + listOf(1, 2, 3).asSequence().drop(1).toList())
    println("zip: " + sequenceOf("a", "b").zip(sequenceOf(1, 2, 3)).toList())
    println("windowed: " + listOf(1, 2, 3, 4).asSequence().windowed(2).map { it.sum() }.toList())

    val seq = words.asSequence().map { it.uppercase() }
    println("lazy: " + seq.take(2).toList())
    println("ticks: " + Ticker("job").ticks(2).toList())
    val pairs = generateSequence(Pair(0, 1)) { (a, b) -> if (a > 20) null else Pair(b, a + b) }
    println("pairs: " + pairs.map { it.first }.toList())
}
