enum class Mode(private val fn: (String) -> String) {
    Upper({ it.uppercase() }),
    Lower({ it.lowercase() });

    fun apply(text: String): String = fn(text)
}

fun main() {
    println(Mode.Upper.apply("abc"))
    println(Mode.Lower.apply("ABC"))
}
