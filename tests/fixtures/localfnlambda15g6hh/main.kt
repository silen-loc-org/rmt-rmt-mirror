object Fallback {
    operator fun invoke(base: String, predicate: (String) -> Boolean = { it.length < 4 }): (String) -> String {
        fun withDefault(value: String?, producer: () -> String) = value ?: producer()

        fun decorate(value: String) =
            withDefault(if (value.length < 4) value else null) {
                listOf(base, value).filter { it != "" }.joinToString(", ")
            }
                .let { withDefault(it) { "none" } }
        return { decorate(it) }
    }
}

fun main() {
    println(Fallback("a")("bc"))
    println(Fallback("a")("long"))
}
