// Char and String arithmetic: a rot13 over a function reference, a polynomial hash on Char.code, digit mapping,
// Char times Int, a letter histogram with IntArray indexed by Char - Char, Char.MIN_VALUE, and a reversed char array.
fun rot(c: Char): Char = if (c.isLetter()) {
    val base = if (c.isUpperCase()) 'A'.code else 'a'.code
    ((c.code - base + 13) % 26 + base).toChar()
} else c

fun hashOf(s: String): Int {
    var h = 0
    for (c in s) h = h * 31 + c.code
    return h
}

fun main() {
    println("Hello, World".map(::rot).joinToString(""))
    println(hashOf("abc"))
    println(hashOf("the quick brown fox"))
    println("abc".hashCode() == hashOf("abc"))
    val digits = "9a7".map { if (it.isDigit()) it - '0' else -1 }
    println(digits)
    println('a'.code + 'b'.code * 2)
    println(('a'.code + 1).toChar().toString() + 'c')
    println("zZ".map { it.code.toByte() })
    val counts = IntArray(26)
    for (c in "banana") counts[c - 'a']++
    println(counts.filter { it > 0 }.toList())
    println(counts[('n' - 'a')])
    val upper = "mixed Case".map { if (it.isLowerCase()) it.uppercaseChar() else it.lowercaseChar() }
    println(upper.joinToString(""))
    println(Char.MIN_VALUE.code + Char.MAX_VALUE.code)
    println('\n'.code - 1)
    println("café".length to "café".map { it.code }.last())
    println("abc".toCharArray().reversed().toCharArray().concatToString())
}
