// Chars and digits: code points, digitToInt, char arithmetic, Char ranges in `when`, and casts.
fun classify(c: Char): String = when (c) {
    in 'a'..'z' -> "lower"
    in 'A'..'Z' -> "upper"
    in '0'..'9' -> "digit"
    ' ', '\t' -> "space"
    else -> "other"
}

fun caesar(s: String, shift: Int): String = s.map { c ->
    when {
        c.isLowerCase() -> 'a' + (c - 'a' + shift).mod(26)
        c.isUpperCase() -> 'A' + (c - 'A' + shift).mod(26)
        else -> c
    }
}.joinToString("")

fun main() {
    println("aZ3 _".map { classify(it) })
    println("2024".sumOf { it.digitToInt() })
    println('a'.code + 1)
    println(97.toChar())
    println('x'.uppercaseChar().code.toString(16))
    println(caesar("Hello, World", 3))
    println(caesar(caesar("abcxyz", 5), -5))
    println(('a' + 2).toString() + ('z' - 'a'))
    val c = 'q'
    println(c.isLetter() && !c.isWhitespace())
    println(c.toString().repeat(3))
    println(Char(65).toString() + Char(0x263A).code)
    println(('a'..'e').map { it.code }.sum())
    println('9' - '0')
    println(charArrayOf('k', 'o').concatToString())
    println(CharArray(3) { ('a' + it) }.joinToString(""))
    println("tab".indexOf('a') + "tab".lastIndexOf('t'))
    var letters = 0
    for (ch in "The Quick, brown fox!") if (ch.isLetter()) letters++
    println(letters)
    println(maxOf('b', 'a', 'c'))
}
