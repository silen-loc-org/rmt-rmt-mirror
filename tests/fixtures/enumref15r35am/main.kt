enum class Mode { A, B }

inline fun <reified T : Enum<T>> pick(): (String) -> T = ::enumValueOf

fun main() {
    println(pick<Mode>()("A"))
}
