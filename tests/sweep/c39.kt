// Word statistics for a fixed text: `lines`, `groupBy`, `sortedWith` with two comparators, `Char` classes, and `String.format` tables.
data class WordStat(val word: String, val count: Int, val firstLine: Int)

fun analyze(text: String): List<WordStat> {
    val firstSeen = LinkedHashMap<String, Int>()
    val counts = HashMap<String, Int>()
    text.lines().forEachIndexed { idx, line ->
        line.split(Regex("[^A-Za-z']+"))
            .filter { it.isNotEmpty() }
            .map { it.lowercase() }
            .forEach { w ->
                firstSeen.putIfAbsent(w, idx + 1)
                counts[w] = (counts[w] ?: 0) + 1
            }
    }
    return firstSeen.map { (w, line) -> WordStat(w, counts.getValue(w), line) }
}

fun letterClasses(text: String): Map<String, Int> {
    val out = linkedMapOf("upper" to 0, "lower" to 0, "digit" to 0, "space" to 0, "other" to 0)
    for (ch in text) {
        val key = when {
            ch.isUpperCase() -> "upper"
            ch.isLowerCase() -> "lower"
            ch.isDigit() -> "digit"
            ch.isWhitespace() -> "space"
            else -> "other"
        }
        out[key] = out.getValue(key) + 1
    }
    return out
}

fun main() {
    val text = """
        The cat sat on the mat.
        The dog didn't sit; the cat did!
        A bird, a cat, and 3 mice.
    """.trimIndent()

    val stats = analyze(text)
    println("distinct=${stats.size}")
    val ranked = stats.sortedWith(compareByDescending<WordStat> { it.count }.thenBy { it.word })
    for (s in ranked.take(5)) {
        println(String.format("%-6s %2d line %d", s.word, s.count, s.firstLine))
    }
    val byLength = stats.groupBy { it.word.length }.toSortedMap()
    byLength.forEach { (len, ws) -> println("$len: ${ws.map { it.word }.sorted()}") }
    println(letterClasses("Ab 1!\n"))
    println(letterClasses(text).values.sum() == text.length)
    val longest = stats.maxByOrNull { it.word.length }
    println("longest=${longest?.word}")
    println(stats.filter { "'" in it.word }.map { it.word })
    println(stats.sumOf { it.count })
    println(stats.partition { it.firstLine == 1 }.first.size)
    println(text.lines().map { it.length })
    println(text.count { it == 'a' || it == 'A' })
    println(text.lineSequence().count { it.contains("cat") })
    println(ranked.last())
}
