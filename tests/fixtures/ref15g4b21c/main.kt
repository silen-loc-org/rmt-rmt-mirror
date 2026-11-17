class Cookie(val name: String) {
    fun keyValue(unquoted: Boolean = false) = name + (if (unquoted) "=u" else "=q")
}

fun List<Cookie>.render() = joinToString("; ", transform = Cookie::keyValue)

fun main() {
    println(listOf(Cookie("a"), Cookie("b")).render())
}
