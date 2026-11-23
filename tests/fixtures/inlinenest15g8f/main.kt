enum class Color { RED, GREEN }

inline fun <reified T : Enum<T>> g(name: String): T = enumValues<T>().first { it.name.equals(name, ignoreCase = true) }

fun main() {
    println(g<Color>("red"))
}
