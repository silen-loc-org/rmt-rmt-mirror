enum class Color { RED, GREEN }

object SB {
    inline fun <reified T : Enum<T>> enum(): (String) -> T = ::enumValueOf
}

inline fun <reified T : Enum<T>> hdr(): (String) -> T = SB.enum<T>()

fun main() {
    val f = hdr<Color>()
    println(f("RED"))
}
