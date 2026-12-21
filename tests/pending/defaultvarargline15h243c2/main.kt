fun joinWith(sep: String, vararg parts: String, suffix: String = "."): String =
    parts.joinToString(sep) + suffix

fun main() {
    println(joinWith(", "))
}
