fun join(vararg parts: String): String = parts.joinToString("-")

fun twice(vararg parts: String): String = join(*parts) + join("x", *parts)

fun main() {
    println(twice("a", "b"))
    println(join(*arrayOf("p", "q")))
}
