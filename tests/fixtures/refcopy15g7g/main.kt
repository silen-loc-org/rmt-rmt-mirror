enum class Color { RED, GREEN }

inline fun <reified T : Enum<T>> pick(): (String) -> T = ::enumValueOf

fun main() {
    val f = pick<Color>()
    println(f("RED"))
}
