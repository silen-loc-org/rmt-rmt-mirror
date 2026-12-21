const val TEXT = """
The quick brown fox jumps over the lazy dog.
The dog barks; the fox runs!
A quick test: 3 foxes, 2 dogs, 10 cats.
"""

fun tokens(s: String): List<String> =
    Regex("[A-Za-z]+").findAll(s).map { it.value.lowercase() }.toList()

fun histogram(words: List<String>): Map<String, Int> {
    val m = LinkedHashMap<String, Int>()
    for (w in words) m[w] = m.getOrDefault(w, 0) + 1
    return m
}

fun wrap(text: String, width: Int): List<String> {
    val lines = mutableListOf<String>()
    val cur = StringBuilder()
    for (word in text.split(Regex("\\s+")).filter { it.isNotEmpty() }) {
        if (cur.isNotEmpty() && cur.length + 1 + word.length > width) {
            lines += cur.toString()
            cur.clear()
        }
        if (cur.isNotEmpty()) cur.append(' ')
        cur.append(word)
    }
    if (cur.isNotEmpty()) lines += cur.toString()
    return lines
}

fun isPalindrome(s: String): Boolean {
    val cleaned = s.filter { it.isLetterOrDigit() }.lowercase()
    return cleaned == cleaned.reversed()
}

fun rle(s: String): String {
    if (s.isEmpty()) return ""
    val sb = StringBuilder()
    var i = 0
    while (i < s.length) {
        var j = i
        while (j < s.length && s[j] == s[i]) j++
        sb.append(j - i).append(s[i])
        i = j
    }
    return sb.toString()
}

fun unrle(s: String): String {
    val sb = StringBuilder()
    var count = 0
    for (c in s) {
        if (c.isDigit()) {
            count = count * 10 + (c - '0')
        } else {
            repeat(count) { sb.append(c) }
            count = 0
        }
    }
    return sb.toString()
}

fun camelToSnake(s: String): String = buildString {
    s.forEachIndexed { i, c ->
        if (c.isUpperCase()) {
            if (i > 0) append('_')
            append(c.lowercaseChar())
        } else {
            append(c)
        }
    }
}

fun main() {
    val lines = TEXT.trim().lines()
    println(lines.size)
    val words = tokens(TEXT)
    println(words.size)
    val freq = histogram(words)
    val top = freq.entries
        .sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
        .take(4)
        .map { "${it.key}:${it.value}" }
    println(top)
    println(freq.keys.count { it.length > 4 })
    println(TEXT.count { it == '\n' })
    println(TEXT.lines().map { it.length })
    println(wrap("the quick brown fox jumps over the lazy dog again and again", 16))
    println(wrap("", 5))
    println(isPalindrome("A man, a plan, a canal: Panama"))
    println(isPalindrome("Kotlin"))
    println(rle("aaabccddddd"))
    println(unrle(rle("aaabccddddd")) == "aaabccddddd")
    println(unrle("12x3y"))
    println(camelToSnake("parseHttpRequestV2"))
    println("  padded ".trim().padStart(10, '*').padEnd(14, '-'))
    println("a,b,,c".split(",").map { it.ifEmpty { "_" } })
    println("Hello World".map { if (it.isUpperCase()) it.lowercaseChar() else it.uppercaseChar() }.joinToString(""))
    println("mississippi".replace("ss", "S").indexOf('S'))
    println("abc".compareTo("abd"))
    println("Kotlin".substring(1, 4).uppercase() + "x".repeat(3))
    println("%s has %d chars".format("word", "word".length))
    println("tab\tsep".split('\t').last())
    println("line1\\nstill".length)
    println("é".length + "😀".length)
    println(buildString { for (c in 'a'..'e' step 2) append(c).append(c.code) })
    println("xyz".toList().reversed().joinToString("-") { it.uppercase() })
}
