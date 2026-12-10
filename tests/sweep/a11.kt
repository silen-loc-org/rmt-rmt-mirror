// buildString and StringBuilder, string templates, and Char, Long and Double arithmetic.
fun caesar(s: String, shift: Int): String = buildString {
    for (c in s) {
        when {
            c in 'a'..'z' -> append('a' + (c - 'a' + shift + 26) % 26)
            c in 'A'..'Z' -> append('A' + (c - 'A' + shift + 26) % 26)
            else -> append(c)
        }
    }
}

fun histogram(words: List<String>): String {
    val sb = StringBuilder()
    for ((i, w) in words.withIndex()) {
        sb.append(i + 1).append(". ").append(w.padEnd(6, '.'))
        sb.append(" ".repeat(w.length)).append('|')
        sb.append("*".repeat(w.length))
        if (i < words.lastIndex) sb.append('\n')
    }
    return sb.toString()
}

fun digitsSum(n: Long): Int {
    var m = if (n < 0) -n else n
    var s = 0
    while (m > 0) {
        s += (m % 10).toInt()
        m /= 10
    }
    return s
}

fun main() {
    val secret = caesar("Hello, World!", 3)
    println(secret)
    println(caesar(secret, -3))
    println(histogram(listOf("ab", "cde", "f")))
    val big = 9_000_000_000L
    println(big * 3)
    println(digitsSum(big + 123))
    println(digitsSum(-98765))
    val c = 'x'
    println(c + 1)
    println(c.code + 1)
    println((c - 'a').toString() + "!")
    println('0' + 7)
    println(('a'..'e').joinToString(""))
    val avg = (1..10).sum() / 4.0
    println(avg)
    println(7 / 2 * 2.0)
    println(7 / 2.0 * 2)
    println(1.0 / 0.0)
    println(0.1 + 0.2)
    println((0.1 + 0.2).toFloat())
    println(2.5f * 2)
    println(Long.MAX_VALUE / 1000)
    println(Int.MAX_VALUE.toLong() + 1)
    println(Int.MAX_VALUE + 1)
    val name = "kt"
    val version = 2.4
    println("$name v$version, ${name.length * 3} chars, ${"nested $name"}")
    println("tab\tend \$5 A")
    val sb = StringBuilder("abc")
    sb.insert(0, "[").append("]").reverse()
    println(sb)
    sb.setCharAt(0, '<')
    println(sb.length.toString() + sb.toString())
    println(sb.deleteCharAt(sb.length - 1))
}
