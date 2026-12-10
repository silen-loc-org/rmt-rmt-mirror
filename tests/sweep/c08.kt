// Text report: padding and alignment, Char arithmetic, String.format and a Java StringBuilder table.
import java.util.Locale

data class Row(val name: String, val qty: Int, val price: Double)

fun caesar(s: String, shift: Int): String = buildString {
    for (ch in s) {
        val out = when (ch) {
            in 'a'..'z' -> 'a' + (ch - 'a' + shift + 26) % 26
            in 'A'..'Z' -> 'A' + (ch - 'A' + shift + 26) % 26
            else -> ch
        }
        append(out)
    }
}

fun histogram(text: String): String {
    val counts = IntArray(26)
    for (ch in text.lowercase()) {
        if (ch in 'a'..'z') counts[ch - 'a']++
    }
    val sb = StringBuilder()
    counts.forEachIndexed { i, n ->
        if (n > 0) sb.append(('a' + i)).append(' ').append("#".repeat(n)).append('\n')
    }
    return sb.toString().trimEnd()
}

fun table(rows: List<Row>): String {
    val nameWidth = rows.maxOf { it.name.length }
    val sb = StringBuilder()
    sb.append("|").append("item".padEnd(nameWidth)).append("|").append("qty".padStart(4)).append("|\n")
    sb.append("|").append("-".repeat(nameWidth)).append("|").append("----").append("|\n")
    for (r in rows) {
        val price = String.format(Locale.ROOT, "%8.2f", r.price)
        sb.append("|").append(r.name.padEnd(nameWidth)).append("|")
            .append(r.qty.toString().padStart(4)).append("|").append(price).append('\n')
    }
    return sb.toString()
}

fun isPalindrome(s: String): Boolean {
    val clean = s.filter { it.isLetterOrDigit() }.lowercase()
    return clean == clean.reversed()
}

fun main() {
    val rows = listOf(
        Row("apple", 3, 0.5),
        Row("kiwi", 12, 1.25),
        Row("watermelon", 1, 4.0),
    )
    print(table(rows))
    println("total=%.2f".format(rows.sumOf { it.qty * it.price }))

    val secret = caesar("Hello, World!", 3)
    println(secret)
    println(caesar(secret, -3))
    println(caesar("xyz ABC", 27))

    println(histogram("Kotlin compiles bytes"))
    println(isPalindrome("A man, a plan, a canal: Panama"))
    println(isPalindrome("kotlin"))

    val codes = "AZaz09".map { it.code }
    println(codes)
    println('a' + 2)
    println('z' - 'a')
    println('7'.digitToInt() + 1)
    println(('A' + 25).isUpperCase())
    println("%-6s|%6s|".format("left", "right"))
    println("%05d %x %o".format(42, 255, 8))
    println("%+.1e".format(12345.678))
    println("tab\tsep".split('\t').map { it.length })
    println("a-b_c d".split('-', '_', ' ').joinToString("+"))
    println("  padded  ".trim().padStart(10, '*').padEnd(12, '#'))
    println("mississippi".replace("ss", "S").indexOf('S'))
    println("ab".compareTo("abc"))
    println("Zebra".lowercase().compareTo("apple"))
    println(listOf("pear", "Fig", "apple").sortedBy { it.lowercase() })
    println(String(charArrayOf('o', 'k')))
    println("x".repeat(0).isEmpty())
}
