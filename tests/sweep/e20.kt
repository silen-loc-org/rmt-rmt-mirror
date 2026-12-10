// Number utilities: tailrec loops, local functions that capture and mutate a counter, a memoized
// closure over a HashMap with getOrPut, Long arithmetic with overflow checks, and a binary search.
var globalCalls = 0

tailrec fun collatzSteps(n: Long, steps: Int = 0): Int {
    globalCalls++
    return when {
        n == 1L -> steps
        n % 2 == 0L -> collatzSteps(n / 2, steps + 1)
        else -> collatzSteps(3 * n + 1, steps + 1)
    }
}

fun makeCounter(): () -> Int {
    var count = 0
    return {
        count += 1
        count
    }
}

fun memoFib(): (Int) -> Long {
    val cache = HashMap<Int, Long>()
    fun fib(n: Int): Long {
        if (n < 2) return n.toLong()
        return cache.getOrPut(n) { fib(n - 1) + fib(n - 2) }
    }
    return ::fib
}

tailrec fun binarySearch(xs: IntArray, target: Int, lo: Int = 0, hi: Int = xs.size - 1): Int {
    if (lo > hi) return -(lo + 1)
    val mid = (lo + hi) ushr 1
    return when {
        xs[mid] == target -> mid
        xs[mid] < target -> binarySearch(xs, target, mid + 1, hi)
        else -> binarySearch(xs, target, lo, mid - 1)
    }
}

fun checkedMul(a: Long, b: Long): Long? {
    val r = a * b
    return if (a != 0L && (r / a != b || (a == -1L && b == Long.MIN_VALUE))) null else r
}

fun factorialUntilOverflow(): Pair<Int, Long> {
    var acc = 1L
    var n = 1
    while (true) {
        val next = checkedMul(acc, n.toLong()) ?: break
        acc = next
        n++
    }
    return (n - 1) to acc
}

fun main() {
    println((1..10).map { collatzSteps(it.toLong()) })
    println(collatzSteps(27))
    println("calls=$globalCalls")
    val c1 = makeCounter()
    val c2 = makeCounter()
    println(listOf(c1(), c1(), c2(), c1()))
    val fib = memoFib()
    println(fib(50))
    println(fib(10) + fib(20))
    val sorted = intArrayOf(1, 3, 5, 7, 9, 11)
    println(binarySearch(sorted, 7))
    println(binarySearch(sorted, 4))
    println(binarySearch(sorted, 100))
    println(binarySearch(IntArray(0), 3))
    println(factorialUntilOverflow())
    println(checkedMul(Long.MIN_VALUE, -1L))
    println(checkedMul(3_000_000_000L, 3L))
    println(Int.MAX_VALUE + 1)
    println(Long.MAX_VALUE / 3)
    println((-7) / 2 to (-7) % 3)
    println(Integer.toBinaryString(42) + " " + 42.toString(16))
}
