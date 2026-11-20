enum class Mode { A, B }

inline fun <reified T : Enum<T>> parse(name: String): T = enumValueOf<T>(name)

fun main() {
    println(parse<Mode>("B"))
}
