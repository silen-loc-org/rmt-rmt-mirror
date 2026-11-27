package p

enum class Color { RED, GREEN }

inline fun <reified T : Enum<T>> pick(): (String) -> T = Mappings.loose<T>()

fun red(): Color = Mappings.loose<Color>()("red")
