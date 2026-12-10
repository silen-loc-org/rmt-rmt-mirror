// A text formatter: word wrap and justify over Char processing, a Line class with a companion factory,
// a small tokenizer that classifies characters with when over ranges, and report output via StringBuilder.
class Line(val words: List<String>, val width: Int) {
    fun plain(): String = words.joinToString(" ")

    fun justified(): String {
        if (words.size == 1) return words[0].padEnd(width)
        val letters = words.sumOf { it.length }
        val gaps = words.size - 1
        val spaces = width - letters
        val base = spaces / gaps
        val extra = spaces % gaps
        val sb = StringBuilder()
        for ((i, w) in words.withIndex()) {
            sb.append(w)
            if (i < gaps) sb.append(" ".repeat(base + if (i < extra) 1 else 0))
        }
        return sb.toString()
    }

    companion object {
        fun fill(words: List<String>, width: Int): List<Line> {
            val out = mutableListOf<Line>()
            var current = mutableListOf<String>()
            var len = 0
            for (w in words) {
                val needed = if (current.isEmpty()) w.length else len + 1 + w.length
                if (needed > width) {
                    out.add(Line(current, width))
                    current = mutableListOf()
                    len = 0
                }
                len += if (current.isEmpty()) w.length else 1 + w.length
                current.add(w)
            }
            if (current.isNotEmpty()) out.add(Line(current, width))
            return out
        }
    }
}

fun classify(c: Char): String = when (c) {
    in 'a'..'z', in 'A'..'Z' -> "letter"
    in '0'..'9' -> "digit"
    '.', ',', ';', ':', '!', '?' -> "punct"
    ' ', '\t', '\n' -> "space"
    else -> "other"
}

fun tokenize(text: String): List<String> {
    val words = mutableListOf<String>()
    val cur = StringBuilder()
    for (c in text) {
        if (classify(c) == "space") {
            if (cur.isNotEmpty()) {
                words.add(cur.toString())
                cur.setLength(0)
            }
        } else {
            cur.append(c)
        }
    }
    if (cur.isNotEmpty()) words.add(cur.toString())
    return words
}

fun main() {
    val text = "The quick brown fox jumps over the lazy dog; then it runs back, twice! Numbers: 42 and 7."
    val words = tokenize(text)
    println(words.size)
    println(words.take(5))
    val lines = Line.fill(words, 24)
    for (ln in lines) {
        println("|${ln.justified()}|")
    }
    println(lines.map { it.words.size })
    println(lines.last().plain())
    val classes = text.map { classify(it) }.groupingBy { it }.eachCount()
    println(classes.toSortedMap())
    println(classify('Q') + " " + classify('7') + " " + classify('#'))
    val report = StringBuilder()
    for ((i, ln) in lines.withIndex()) {
        report.append(String.format("%02d:%d", i, ln.plain().length)).append(';')
    }
    println(report)
    val narrow = Line.fill(listOf("aa", "bbbb", "c"), 5)
    println(narrow.map { it.plain() })
    println(narrow.map { it.justified() })
    println(tokenize("  \t lead and  trail  \n").joinToString("|"))
    println(Line(listOf("solo"), 9).justified().length)
}
