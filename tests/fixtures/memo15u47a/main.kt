val memo = HashMap<Int, Long>()

fun ways(n: Int): Long {
    if (n < 0) return 0L
    if (n == 0) return 1L
    memo[n]?.let { return it }
    val r = ways(n - 1) + ways(n - 2) + ways(n - 3)
    memo[n] = r
    return r
}

fun main() {
    println(ways(10))
}
