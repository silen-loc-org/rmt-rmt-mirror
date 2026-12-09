enum class Mode { A, B }

inline fun <reified E : Enum<E>> all(): Array<E> = enumValues<E>()

fun main() {
    println(all<Mode>().size)
}
