private val PATTERN: (String) -> Boolean = "^[a-z-]+$".toRegex()
    .let { { part -> part.length in 2..32 && it.matches(part) } }

fun main() {
    println(PATTERN("abc"))
}
