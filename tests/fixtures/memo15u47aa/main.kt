val memo = HashMap<Int, Long>()

fun foo(n: Int): Long? = memo[n]

fun cached(n: Int): Long {
    val c = memo[n]
    if (c != null) return c
    val r = n.toLong() * 2L
    memo[n] = r
    return r
}

fun pA(n: Int): Long {
    val c: Long? = memo[n]
    if (c != null) return c
    return 0L
}

fun pB(n: Int): Long {
    val c = foo(n)
    if (c != null) return c
    return 0L
}

fun pD(n: Int): Long {
    val c = memo[n]
    if (c != null) return c + 1L
    return 0L
}

fun pE(n: Int): Long {
    val c = memo[n]
    if (c != null) {
        return c
    }
    return 0L
}

fun k(s: String?): Int {
    val c = s
    if (c != null) return c.length
    return 0
}

fun k2(s: String?): Int {
    if (s != null) return s.length
    return 0
}

fun main() {
    println(cached(3))
    println(cached(3))
    println(pA(3))
    println(pB(3))
    println(pD(3))
    println(pE(3))
    println(k("ab"))
    println(k2("ab"))
}
