fun f(s: String?): String? = s?.let { it.replaceFirstChar { c -> c.uppercaseChar() } }

fun main() {
    println(f("abc"))
    println(f(null))
}
