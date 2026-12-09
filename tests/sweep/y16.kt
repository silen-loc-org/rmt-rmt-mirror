// Local functions and closures: capture, recursion inside a function, and a counter factory.
fun fibMemo(limit: Int): List<Long> {
    val memo = HashMap<Int, Long>()
    fun fib(n: Int): Long {
        if (n < 2) return n.toLong()
        memo[n]?.let { return it }
        val v = fib(n - 1) + fib(n - 2)
        memo[n] = v
        return v
    }
    return (0..limit).map { fib(it) }
}

fun countdownPrinter(prefix: String): () -> Unit {
    var left = 3
    return {
        if (left > 0) println("$prefix $left") else println("$prefix liftoff")
        left--
    }
}

fun validate(values: List<Int>): String {
    var errors = 0
    fun check(v: Int, msg: String) {
        if (v < 0) {
            errors++
            println("error: $msg ($v)")
        }
    }
    values.forEachIndexed { i, v -> check(v, "item $i") }
    return "errors=$errors"
}

fun outer(): Int {
    var total = 0
    fun addSquares(upto: Int) {
        for (i in 1..upto) total += i * i
    }
    addSquares(3)
    addSquares(2)
    return total
}

fun main() {
    println(fibMemo(12))
    val tick = countdownPrinter("T-")
    repeat(4) { tick() }
    println(validate(listOf(3, -1, 4, -5)))
    println(outer())
    val makers = (1..3).map { k -> { x: Int -> x * k } }
    println(makers.map { it(10) })
    fun localExt(s: String) = s.length * 2
    println(localExt("abcd"))
    var acc = ""
    fun append(s: String): String {
        acc += s
        return acc
    }
    append("x")
    println(append("y"))
}
