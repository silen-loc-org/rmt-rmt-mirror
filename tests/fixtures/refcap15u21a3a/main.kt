fun memoFib(): (Int) -> Long {
    val cache = HashMap<Int, Long>()
    fun fib(n: Int): Long {
        if (n < 2) return n.toLong()
        return cache.getOrPut(n) { fib(n - 1) + fib(n - 2) }
    }
    return ::fib
}

fun plusOne(): (Int) -> Int {
    fun g(n: Int): Int = n + 1
    return ::g
}

fun main() {
    println(memoFib()(20))
    println(plusOne()(20))
}
