private fun Char.isAsciiLetter() = this in 'a'..'z' || this in 'A'..'Z'

fun digit(c: Char): Boolean = c in '0'..'9'

fun first(s: String): Boolean = s[0] in 'a'..'z'

fun letter(s: String): Boolean = s[1].isAsciiLetter()

fun main() {
    println(letter("ab1"))
    println(digit('5'))
    println(first("x"))
}
