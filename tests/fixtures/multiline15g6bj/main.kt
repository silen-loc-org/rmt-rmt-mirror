import java.util.Locale

class Box<T>(val type: Class<T>, val f: (String) -> T, val g: (T) -> String) {
    companion object {
        inline operator fun <reified T> invoke(noinline f: (String) -> T, noinline g: (T) -> String) = Box(T::class.java, f, g)
    }
}

fun locale() = Box(
    { s -> Locale.forLanguageTag(s) },
    Locale::toLanguageTag
)

fun lambdas() = Box(
    { s -> s.length },
    { it.toString() }
)

fun direct() = Box(
    { s -> s.length },
    Int::toString
)

fun take(f: (String) -> Int, g: (Locale) -> String) = g

fun plain() = take(
    { s -> s.length },
    Locale::toLanguageTag
)

fun main() {
    println(plain())
    println(locale().type)
    println(lambdas().type)
    println(direct().type)
}
