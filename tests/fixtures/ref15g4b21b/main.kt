class Cookie(val name: String) {
    fun keyValue(): String = name + "=x"
}

fun List<Cookie>.render() = joinToString("; ", transform = Cookie::keyValue)

fun main() {
    println(listOf(Cookie("a"), Cookie("b")).render())
}
