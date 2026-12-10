// Text rendering: buildString, repeat, lines, trimIndent, padding tables, and a simple wrap function.
fun table(headers: List<String>, rows: List<List<String>>): String {
    val widths = headers.indices.map { i ->
        maxOf(headers[i].length, rows.maxOfOrNull { it.getOrElse(i) { "" }.length } ?: 0)
    }
    return buildString {
        appendRow(this, headers, widths)
        append(widths.joinToString("-+-") { "-".repeat(it) })
        append('\n')
        for (r in rows) appendRow(this, r, widths)
    }.trimEnd()
}

fun appendRow(sb: StringBuilder, cells: List<String>, widths: List<Int>) {
    sb.append(cells.mapIndexed { i, c -> c.padEnd(widths[i]) }.joinToString(" | "))
    sb.append('\n')
}

fun wrap(text: String, width: Int): List<String> {
    val out = mutableListOf<String>()
    val current = StringBuilder()
    for (word in text.split(' ').filter { it.isNotEmpty() }) {
        if (current.isNotEmpty() && current.length + 1 + word.length > width) {
            out.add(current.toString())
            current.clear()
        }
        if (current.isNotEmpty()) current.append(' ')
        current.append(word)
    }
    if (current.isNotEmpty()) out.add(current.toString())
    return out
}

fun indentBlock(block: String, n: Int): String =
    block.lines().joinToString("\n") { if (it.isBlank()) it else " ".repeat(n) + it }

fun main() {
    val headers = listOf("name", "qty", "note")
    val rows = listOf(
        listOf("bolt", "40", "steel"),
        listOf("washer", "7", ""),
        listOf("gear", "1200", "heavy duty")
    )
    println(table(headers, rows))
    println()

    val paragraph = "The quick brown fox jumps over the lazy dog and keeps running far away"
    val wrapped = wrap(paragraph, 20)
    wrapped.forEachIndexed { i, line -> println("%02d|%-20s|".format(i + 1, line)) }
    println(wrapped.maxOf { it.length })

    val banner = """
        |Report
        |  section one
        |  section two
    """.trimMargin()
    println(banner.lines().size)
    println(indentBlock(banner, 2))

    val raw = """
        first
          second
        third
    """.trimIndent()
    println(raw)
    println(raw.lines().map { it.length })

    val sb = buildString {
        repeat(3) { i -> append("[$i]") }
        insert(0, "<")
        append(">")
    }
    println(sb)
    println(sb.length)
    println("a\tb".replace('\t', ' ').split(' ').joinToString("_"))
    println("multi\nline\ntext".lines().last().uppercase())
    println("  padded  ".trim().padStart(10, '*').padEnd(12, '#'))
    println("x".repeat(0).isEmpty())
}
