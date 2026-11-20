class Cookie(val name: String, val value: String) {
    fun keyValue(unquoted: Boolean = false) = "$name=" + (if (unquoted) value else "\"$value\"")
}

private fun List<Cookie>.joined(): String = joinToString("; ", transform = Cookie::keyValue)

fun main() {
    println(listOf(Cookie("a", "1"), Cookie("b", "2")).joined())
}
