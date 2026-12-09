// Lambdas capturing vars of Int, Long and Char, an inline function with a lambda parameter that returns Long,
// a counter closure over a local var, an extension with a receiver lambda, and a sequence with generateSequence.
inline fun repeatFold(n: Int, init: Long, step: (Long, Int) -> Long): Long {
    var acc = init
    for (i in 0 until n) acc = step(acc, i)
    return acc
}

inline fun <T> T.applyIf(cond: Boolean, f: T.() -> Unit): T {
    if (cond) f()
    return this
}

fun makeCounter(): () -> Int {
    var c = 0
    return {
        c++
        c
    }
}

fun sumWith(f: (Int) -> Double): Double {
    var t = 0.0
    for (i in 1..4) t += f(i)
    return t
}

fun main() {
    var hits = 0
    var sum = 0L
    val r = repeatFold(5, 1L) { acc, i ->
        hits++
        sum += i
        acc * (i + 2)
    }
    println("$r $hits $sum")
    val counter = makeCounter()
    counter()
    counter()
    println(counter())
    val pct = (0..4).map { it * 25 }.applyIf(true) { }.size
    println(pct)
    var flag = false
    val res = listOf(3, 9, 12).fold(0L) { a, x ->
        if (x > 10) flag = true
        a + x * 1_000_000_000L
    }
    println("$res $flag")
    val doubler: (Int) -> Long = { it * 2L }
    println(doubler(2_000_000_000))
    var lastSeen: Char = '?'
    "xyz".forEach { lastSeen = it }
    println(lastSeen)
    val firstEven = generateSequence(1) { it + 1 }.first { it % 2 == 0 }
    println(firstEven)
    println(sumWith { it * 1.5 })
    println(sumWith { (it shl 1).toDouble() })
}
