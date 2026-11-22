class BD<I, O>(val asOut: (I) -> O, val asIn: (O) -> I)

fun nonEmpty() = BD({ s: String -> s.ifEmpty { throw IllegalArgumentException("String cannot be empty") } }, { it })

fun main() {
    println(nonEmpty().asOut("a"))
}
