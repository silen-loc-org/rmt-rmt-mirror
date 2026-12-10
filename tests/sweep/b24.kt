// Caesar and Vigenere ciphers with Char arithmetic, a letter frequency table, and round trips.
const val ALPHA = 26

fun shiftChar(c: Char, k: Int): Char = when {
    c in 'a'..'z' -> 'a' + ((c - 'a' + k) % ALPHA + ALPHA) % ALPHA
    c in 'A'..'Z' -> 'A' + ((c - 'A' + k) % ALPHA + ALPHA) % ALPHA
    else -> c
}

fun caesar(text: String, k: Int): String = text.map { shiftChar(it, k) }.joinToString("")

fun vigenere(text: String, key: String, decrypt: Boolean = false): String {
    val sb = StringBuilder(text.length)
    var j = 0
    for (c in text) {
        if (!c.isLetter()) {
            sb.append(c)
            continue
        }
        val shift = key[j % key.length].lowercaseChar() - 'a'
        sb.append(shiftChar(c, if (decrypt) -shift else shift))
        j++
    }
    return sb.toString()
}

fun letterFreq(text: String): Map<Char, Int> {
    val freq = sortedMapOf<Char, Int>()
    for (c in text.lowercase()) {
        if (c.isLetter()) freq[c] = (freq[c] ?: 0) + 1
    }
    return freq
}

fun rot13Twice(s: String): Boolean = caesar(caesar(s, 13), 13) == s

fun isPangram(s: String): Boolean {
    val seen = BooleanArray(ALPHA)
    for (c in s.lowercase()) {
        if (c in 'a'..'z') seen[c - 'a'] = true
    }
    return seen.all { it }
}

fun main() {
    val msg = "Hello, World! xyz"
    val enc = caesar(msg, 3)
    println(enc)
    println(caesar(enc, -3))
    println(caesar(msg, 29) == enc)
    println(rot13Twice(msg))

    val secret = vigenere("Attack at dawn!", "lemon")
    println(secret)
    println(vigenere(secret, "lemon", decrypt = true))

    val freq = letterFreq("The quick brown fox jumps over the lazy dog")
    println(freq.size)
    println(freq.entries.filter { it.value > 2 }.map { "${it.key}${it.value}" })
    println(freq.maxByOrNull { it.value }?.key)

    println(isPangram("The quick brown fox jumps over the lazy dog"))
    println(isPangram("hello"))

    println('a' + 2)
    println(('z' - 'a'))
    println('A'.code + 1)
    println(Char(98))
    println('x'.isLetter() && '4'.isDigit() && ' '.isWhitespace())
    println("Kotlin".map { if (it.isUpperCase()) it.lowercaseChar() else it.uppercaseChar() }.joinToString(""))

    val table = ('a'..'e').map { c -> "$c=${c.code - 'a'.code}" }
    println(table)
    println(('a'..'z').filter { it in "aeiou" })
    println(caesar("", 5).isEmpty())
    println(vigenere("123 !", "k") == "123 !")
}
