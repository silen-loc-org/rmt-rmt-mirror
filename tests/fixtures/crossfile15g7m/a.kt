enum class Color { RED, GREEN }

class BD<I, O>(val f: (I) -> O)

inline fun <reified T : Enum<T>> enum3(): BD<String, T> = BD(::enumValueOf)
