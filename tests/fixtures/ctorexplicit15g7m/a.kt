enum class Color { RED, GREEN }

class BD<I, O>(val f: (I) -> O)

object SB {
    inline fun <reified T : Enum<T>> enum(): BD<String, T> = BD<String, T>(::enumValueOf)
}
