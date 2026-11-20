enum class Mode { A, B }

inline fun <reified T : Enum<T>> all(): List<String> = enumValues<T>().map { it.name }

fun main() {
    println(all<Mode>())
    println(enumValues<Mode>().size)
}
