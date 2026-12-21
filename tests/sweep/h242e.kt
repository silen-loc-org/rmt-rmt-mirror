fun caesar(text: String, shift: Int): String = buildString {
    for (ch in text) {
        val out = when {
            ch.isUpperCase() -> 'A' + (ch - 'A' + shift).mod(26)
            ch.isLowerCase() -> 'a' + (ch - 'a' + shift).mod(26)
            else -> ch
        }
        append(out)
    }
}

fun digitSum(s: String): Int = s.filter { it.isDigit() }.map { it - '0' }.sum()

fun initials(name: String): String = name
    .split(" ")
    .filter { it.isNotBlank() }
    .map { it.first().uppercaseChar() }
    .joinToString("")

fun isPalindrome(s: String): Boolean {
    val letters = s.filter { it.isLetterOrDigit() }.lowercase()
    return letters == letters.reversed()
}

fun hexValue(c: Char): Int = when (c) {
    in '0'..'9' -> c - '0'
    in 'a'..'f' -> c - 'a' + 10
    in 'A'..'F' -> c - 'A' + 10
    else -> throw IllegalArgumentException("bad hex digit: $c")
}

fun rot13(s: String): String = s.map { ch ->
    if (ch.isLetter()) {
        val base = if (ch.isUpperCase()) 'A' else 'a'
        base + (ch - base + 13) % 26
    } else ch
}.joinToString("")

fun main() {
    println(caesar("Hello, World!", 3))
    println(caesar(caesar("Kotlin Rust", 7), -7))
    println("digits: ${digitSum("a1b2c3d45")}")
    println("initials: ${initials("  grace  brewster hopper ")}")
    println("palindrome: ${isPalindrome("A man, a plan, a canal: Panama")} ${isPalindrome("rmt")}")
    val hex = "ff7A"
    println("hex value: ${hex.fold(0) { acc, c -> acc * 16 + hexValue(c) }}")
    println(rot13("Attack at Dawn"))
    println(rot13(rot13("round trip")))
    println('a'.code + 1)
    println(('a' + 2).toString() + Character.toChars(66)[0])
    println(Character.isWhitespace(' ') && !Character.isLetter('3'))
    println('7'.digitToInt() * 6)
    println(65.toChar())
    println(Character.getNumericValue('z'))
    val counts = IntArray(26)
    for (ch in "mississippi") counts[ch - 'a']++
    val report = (0 until 26).filter { counts[it] > 0 }.joinToString(" ") { "${'a' + it}=${counts[it]}" }
    println(report)
    println('x'.isLetter() to 'x'.uppercaseChar())
}
