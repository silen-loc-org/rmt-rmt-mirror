enum class Color { RED, GREEN }

object SB {
    inline fun <reified T : Enum<T>> enum(): (String) -> T = ::enumValueOf
}
