object V {
    private val FORMAT: (String) -> Boolean = "^[a-f]+$".toRegex()
        .let { { part -> part.length in 1..3 && it.matches(part) } }

    val y = "^[a-f]+$".toRegex()
        .let { it.pattern.length }
    val z = "^[a-f]+$".toRegex().let { it.pattern.length }

    operator fun invoke(reject: String? = null, pred: (String) -> Boolean = FORMAT): (List<String>) -> String =
        { parts ->
            when {
                parts.all(pred) -> "ok"
                else -> when {
                    reject != null -> reject.uppercase()
                    else -> parts.joinToString()
                }
            }
        }
}

fun g(): Int {
    val x = "^[a-f]+$".toRegex()
        .let { it.pattern.length }
    return x
}

fun main() {
    println(V()(listOf("ab")))
    println(V("no")(listOf("xyz1")))
    println(g() + V.y + V.z)
}
