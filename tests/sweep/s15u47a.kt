// Memo lookups with `?.let { return it }` after a branch: a Long memo, a local fun memo, and a plain value memo.
val memo = HashMap<Int, Long>()
val small = HashMap<Int, Int>()

fun ways(n: Int): Long {
    if (n < 0) return 0L
    if (n == 0) return 1L
    memo[n]?.let { return it }
    val r = ways(n - 1) + ways(n - 2) + ways(n - 3)
    memo[n] = r
    return r
}

fun pick(n: Int): Long {
    memo[n]?.let { return it }
    return -1L
}

fun smallOr(n: Int): Int {
    if (n > 100) println("big")
    small[n]?.let { return it }
    return 7
}

fun fibMemo(limit: Int): List<Long> {
    val cache = HashMap<Int, Long>()
    fun fib(n: Int): Long {
        if (n < 2) return n.toLong()
        cache[n]?.let { return it }
        val v = fib(n - 1) + fib(n - 2)
        cache[n] = v
        return v
    }
    return (0..limit).map { fib(it) }
}

fun main() {
    println(ways(10))
    println(ways(40))
    println(memo.size > 30)
    println(pick(3))
    small[4] = 9
    println(smallOr(4))
    println(smallOr(200))
    println(fibMemo(12))
}
