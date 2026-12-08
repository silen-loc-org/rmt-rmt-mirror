class Lens(val name: String) {
    infix fun of(value: String): String = "$name=$value"
}

class Filter(val f: (String) -> (Int) -> String)

class Policy(val methods: List<Int>, val flag: Boolean)

object Joiner {
    private fun List<String>.joined() = joinToString(", ")

    fun all(vararg parts: String) = parts.joinToString("; ")

    operator fun invoke(policy: Policy) = Filter { next ->
        { req ->
            val origin: String? = if (req > 0) "o" else null
            origin?.let {
                all(
                    Lens("a") of "x",
                    Lens("b") of policy.methods.map { m -> m.toString() }.joined(),
                )
            } ?: next
        }
    }
}

fun main() {
    println(Joiner(Policy(listOf(1, 2), true)).f("n")(1))
}
