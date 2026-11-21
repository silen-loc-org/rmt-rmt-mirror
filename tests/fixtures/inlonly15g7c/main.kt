fun g(s: String): Boolean {
    return s.isEmpty()
}

fun f(xs: List<String>): Boolean {
    val c = xs.filter { it.isEmpty() }
    return c.isEmpty()
}

fun main() {
    println(g("a"))
    println(f(listOf("a", "")))
}
