class Mapping<A, B>(val c: Class<*>, val asOut: (A) -> B, val asIn: (B) -> A) {
    companion object {
        inline operator fun <A, reified B> invoke(noinline asOut: (A) -> B, noinline asIn: (B) -> A) =
            Mapping(B::class.java, asOut, asIn)
    }
}

object Mappings {
    inline fun <reified T : Enum<T>> lenient() = Mapping(
        { text: String -> enumValues<T>().first { it.name.equals(text, ignoreCase = true) } },
        Enum<T>::name
    )
}

enum class Color { RED, GREEN }

@PublishedApi
internal fun <A, B> wrap(mapping: Mapping<A, B>): Mapping<A, B> = mapping

inline fun <reified T : Enum<T>> colors(strict: Boolean = true) =
    wrap(if (strict) Mappings.lenient<T>() else Mappings.lenient<T>())

fun lenientColor() = Mappings.lenient<Color>()

fun defaultColors() = colors<Color>()

fun main() {
    println(lenientColor().asOut("red"))
    println(defaultColors().asOut("green"))
}
