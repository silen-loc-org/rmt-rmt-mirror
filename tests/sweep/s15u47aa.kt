val memo = HashMap<Int, Long>()

fun cached(n: Int): Long {
    val c = memo[n]
    if (c != null) return c
    val r = n.toLong() * 2L
    memo[n] = r
    return r
}

fun named(s: String?): Int {
    val c = s
    if (c != null) return c.length
    return -1
}

fun main() {
    println(cached(3))
    println(cached(3))
    println(cached(5))
    println(named("abc"))
    println(named(null))
}
