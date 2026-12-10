// Tokenizer with a sealed token hierarchy, regex find and replace, and Char checks.
val WORD = Regex("[A-Za-z]+")
val DATE = Regex("(\\d{4})-(\\d{2})-(\\d{2})")

sealed class Token {
    abstract val text: String

    data class Word(override val text: String) : Token()
    data class Num(override val text: String) : Token()
    data class Other(override val text: String) : Token()
}

fun tokenize(src: String): List<Token> {
    val out = ArrayList<Token>()
    var i = 0
    while (i < src.length) {
        val c = src[i]
        when {
            c.isWhitespace() -> i++
            c.isLetter() -> {
                val w = src.substring(i).takeWhile { it.isLetter() }
                out.add(Token.Word(w))
                i += w.length
            }
            c.isDigit() -> {
                val n = src.substring(i).takeWhile { it.isDigit() || it == '.' }
                out.add(Token.Num(n))
                i += n.length
            }
            else -> {
                out.add(Token.Other(c.toString()))
                i++
            }
        }
    }
    return out
}

fun summarize(tokens: List<Token>): Map<String, Int> {
    val counts = linkedMapOf<String, Int>()
    for (t in tokens) {
        val key = when (t) {
            is Token.Word -> "word"
            is Token.Num -> "num"
            is Token.Other -> "other"
        }
        counts[key] = (counts[key] ?: 0) + 1
    }
    return counts
}

fun redactDates(text: String): String =
    DATE.replace(text) { m ->
        val (y, mo, d) = m.destructured
        "$d/$mo/$y"
    }

fun firstWordLongerThan(text: String, n: Int): String? =
    WORD.findAll(text).map { it.value }.firstOrNull { it.length > n }

fun vowelRatio(word: String): Double {
    if (word.isEmpty()) return 0.0
    val vowels = word.lowercase().count { it in "aeiou" }
    return vowels.toDouble() / word.length
}

fun main() {
    val text = "Order 42 shipped on 2024-03-15, item 7.5kg; call Maria (ext 310)!"
    val tokens = tokenize(text)
    println("tokens=${tokens.size}")
    tokens.take(6).forEach { println("${it::class.simpleName}:${it.text}") }
    println(summarize(tokens))
    println(redactDates(text))
    println(firstWordLongerThan(text, 5) ?: "none")
    println(firstWordLongerThan(text, 50) ?: "none")
    val words = tokens.filterIsInstance<Token.Word>().map { it.text }
    println(words.joinToString("|"))
    for (w in words) {
        println("%-8s %.2f".format(w, vowelRatio(w)))
    }
    val digits = tokens.filterIsInstance<Token.Num>().sumOf { it.text.toDoubleOrNull() ?: 0.0 }
    println("numeric sum=$digits")
    val cleaned = text.replace(Regex("[^A-Za-z0-9 ]"), "").replace(Regex("\\s+"), " ")
    println(cleaned)
    val caps = text.split(" ").filter { it.first().isUpperCase() }
    println(caps)
    val punct = text.count { !it.isLetterOrDigit() && !it.isWhitespace() }
    println("punct=$punct")
}
