fun f(s: String?): String? = s?.let { it.replaceFirstChar { c -> c.uppercaseChar() } }

fun g(s: String?): String {
    val n = s?.let { it.replaceFirstChar { c -> c.uppercaseChar() } } ?: "x"
    return n
}

fun main() {
    println(f("abc"))
    println(f(null))
    println(g("abc"))
    println(g(null))
}
