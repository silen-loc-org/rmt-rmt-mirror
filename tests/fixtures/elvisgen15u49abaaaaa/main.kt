fun f(m: Map<String, List<Int>>?): Int {
    val x = m?.get("a") ?: emptyList()
    return x.size
}

fun lookup(): Map<String, Int>? = null

fun g(): Int {
    val y: Map<String, Int> = lookup() ?: emptyMap()
    return y.size
}

fun h(s: String?): Int {
    val x = s?.let { listOf(it) } ?: emptyList()
    return x.size
}

fun k(m: Map<String, Int>?, key: String): Int {
    val v = m?.get(key)?.let { listOf(it) } ?: emptyList()
    return v.size
}

fun p(xs: List<String>): Int {
    val y = xs.firstOrNull()?.let { mapOf(it to 1) } ?: emptyMap()
    return y.size
}

fun c4(s: String?): Int {
    val x = s?.split(",") ?: emptyList()
    return x.size
}

fun main() {
    println(f(null))
    println(g())
    println(h(null))
    println(k(null, "a"))
    println(p(listOf()))
    println(c4("a,b"))
}
