fun first(text: String): Char = text[0]

fun second(text: String): Char {
    val letter = text[1]
    return letter
}

fun main() {
    println(first("xy"))
    println(second("xy"))
}
