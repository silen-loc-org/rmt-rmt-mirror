class Lens(val name: String) {
    infix fun of(value: String): String = "$name=$value"
}

object Joiner {
    private fun List<String>.joined() = joinToString(", ")

    fun all(vararg parts: String) = parts.joinToString("; ")

    fun describe(names: List<Int>, flag: Boolean): String? = if (flag) {
        all(
            Lens("a") of "x",
            Lens("b") of names.map { name -> name.toString() }
                .joined(),
        )
    } else {
        null
    }
}

fun main() {
    println(Joiner.describe(listOf(1, 2), true))
}
