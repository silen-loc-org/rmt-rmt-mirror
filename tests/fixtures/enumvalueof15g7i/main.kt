enum class Color { RED, GREEN }

inline fun <reified T : Enum<T>> g(s: String): T = enumValueOf<T>(s)

fun main() {
    val c = g<Color>("RED")
}
