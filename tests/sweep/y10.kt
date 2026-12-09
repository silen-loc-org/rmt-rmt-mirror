// Sequences: lazy evaluation order, generateSequence, take/takeWhile, and an infinite source.
fun collatz(start: Long): Sequence<Long> = generateSequence(start) { n ->
    when {
        n == 1L -> null
        n % 2 == 0L -> n / 2
        else -> 3 * n + 1
    }
}

fun primes(): Sequence<Int> = sequence {
    var n = 2
    while (true) {
        if ((2 until n).none { n % it == 0 }) yield(n)
        n++
    }
}

fun main() {
    val seq = sequenceOf(1, 2, 3, 4).map { n ->
        println("map $n")
        n * n
    }.filter { n ->
        println("filter $n")
        n % 2 == 0
    }
    println("built")
    println(seq.toList())
    println(collatz(6).toList())
    println(collatz(27).count())
    println(collatz(7).maxOrNull())
    println(primes().take(8).toList())
    println(primes().takeWhile { it < 20 }.sum())
    println(primes().drop(3).first())
    val words = sequenceOf("alpha", "beta", "gamma")
    println(words.mapIndexed { i, w -> "$i:$w" }.joinToString(","))
    println(generateSequence(1) { it * 3 }.takeWhile { it < 500 }.last())
    val it = primes().iterator()
    println(it.next() + it.next() + it.next())
    println(words.flatMap { it.asSequence() }.count { it == 'a' })
    println((1..5).asSequence().windowed(2).map { it.sum() }.toList())
}
