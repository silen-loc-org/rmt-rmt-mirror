class Fib(val limit: Long) : Iterable<Long> {
    override fun iterator(): Iterator<Long> = iterator {
        var a = 0L
        var b = 1L
        while (a < limit) {
            yield(a)
            val t = a + b
            a = b
            b = t
        }
    }
}

fun primes(limit: Int): Sequence<Int> = sequence {
    val seen = ArrayList<Int>()
    for (n in 2..limit) {
        var isP = true
        for (p in seen) {
            if (p * p > n) break
            if (n % p == 0) {
                isP = false
                break
            }
        }
        if (isP) {
            seen += n
            yield(n)
        }
    }
}

fun grid(rows: Int, cols: Int): Sequence<String> = sequence {
    var count = 0
    outer@ for (r in 0 until rows) {
        for (c in 0 until cols) {
            if ((r + c) % 3 == 0) continue
            if (r * c > 6) break@outer
            count++
            yield("$r,$c")
        }
    }
    yield("count=$count")
}

fun tokens(src: String): Sequence<String> = sequence {
    var cur = StringBuilder()
    for (ch in src) {
        when {
            ch.isDigit() -> cur.append(ch)
            ch == ' ' -> {
                if (cur.isNotEmpty()) {
                    yield(cur.toString())
                    cur = StringBuilder()
                }
            }
            else -> {
                if (cur.isNotEmpty()) {
                    yield(cur.toString())
                    cur = StringBuilder()
                }
                yield(ch.toString())
            }
        }
    }
    if (cur.isNotEmpty()) yield(cur.toString())
}

fun nested(): Sequence<Pair<Int, Int>> = sequence {
    yieldAll(listOf(1, 2).map { it to it })
    yieldAll(sequenceOf(10, 20).map { 0 to it })
    for (i in 0..2) {
        val v = if (i % 2 == 0) i * 100 else -i
        yield(i to v)
    }
}

fun labelled(words: List<String>): Sequence<String> = sequence {
    var skipped = 0
    for (w in words) {
        val out = when (w.length) {
            0 -> {
                skipped++
                continue
            }
            1, 2 -> "short:$w"
            in 3..4 -> "mid:$w"
            else -> "long:${w.take(3)}"
        }
        yield(out)
    }
    yield("skipped=$skipped")
}

fun counterSeq(start: Int): Sequence<Int> = sequence {
    var i = start
    while (true) {
        yield(i)
        i += if (i % 2 == 0) 3 else 1
        if (i > 40) break
    }
}

fun main() {
    println(primes(60).toList())
    println(primes(100).count())
    println(grid(4, 5).toList())
    println(tokens("12+3 *45 (7)").toList())
    println(nested().toList())
    println(labelled(listOf("", "a", "abc", "wxyz", "", "hello")).toList())
    println(Fib(100).toList())
    println(Fib(10).sum())
    println(counterSeq(1).toList())
    println(sequence { var i = 0; while (true) yield(i++) }.take(5).toList())
    println(primes(30).takeWhile { it < 15 }.map { it * it }.toList())

    val lazyLog = mutableListOf<String>()
    val pipeline = sequence {
        for (i in 1..4) {
            lazyLog += "make $i"
            yield(i)
        }
    }.map { it * 10 }.filter { it > 10 }
    println("before")
    println(pipeline.first())
    println(lazyLog)
    println(pipeline.toList())
    println(lazyLog.size)

    val it2 = iterator {
        var n = 0
        repeat(3) {
            yield("r$n")
            n += 2
        }
        yield("end$n")
    }
    while (it2.hasNext()) print(it2.next() + " ")
    println()
}
