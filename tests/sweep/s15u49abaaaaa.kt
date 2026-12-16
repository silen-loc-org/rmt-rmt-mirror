fun lookup(n: Int): Map<String, Int>? = if (n > 0) mapOf("a" to n) else null

fun firstTwo(m: Map<String, List<Int>>?, key: String): Int {
    val x = m?.get(key) ?: emptyList()
    return x.size
}

fun sizeOrZero(n: Int): Int {
    val y: Map<String, Int> = lookup(n) ?: emptyMap()
    return y.size
}

fun words(s: String?): Int {
    val x = s?.split(",") ?: emptyList()
    return x.size
}

fun wrapped(s: String?): Int {
    val x = s?.let { listOf(it) } ?: emptyList()
    return x.size
}

fun main() {
    println(firstTwo(null, "a"))
    println(firstTwo(mapOf("a" to listOf(1, 2)), "a"))
    println(sizeOrZero(0))
    println(sizeOrZero(3))
    println(words(null))
    println(words("a,b,c"))
    println(wrapped(null))
    println(wrapped("q"))
}
