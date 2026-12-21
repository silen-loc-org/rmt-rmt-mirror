import java.util.Locale

data class Reading(val sensor: String, val value: Double, val unit: Char)

fun parseReading(line: String): Reading? {
    val m = Regex("^([a-z]+)=(-?\\d+(?:\\.\\d+)?)([CFK])$").find(line.trim()) ?: return null
    val (sensor, num, unit) = m.destructured
    return Reading(sensor, num.toDouble(), unit[0])
}

fun toCelsius(r: Reading): Double = when (r.unit) {
    'C' -> r.value
    'F' -> (r.value - 32.0) * 5.0 / 9.0
    'K' -> r.value - 273.15
    else -> error("unit ${r.unit}")
}

fun table(rows: List<List<String>>): String {
    val widths = IntArray(rows.maxOf { it.size })
    for (row in rows) for ((i, cell) in row.withIndex()) widths[i] = maxOf(widths[i], cell.length)
    return rows.joinToString("\n") { row ->
        row.withIndex().joinToString(" | ") { (i, cell) -> cell.padEnd(widths[i]) }
    }
}

fun wrap(text: String, width: Int): List<String> {
    val lines = mutableListOf<String>()
    val cur = StringBuilder()
    for (word in text.split(Regex("\\s+"))) {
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

fun main() {
    val input = """
        temp=21.5C
        temp=70F
        hum=40K
        bogus line
        pressure=-3.25K
    """.trimIndent()
    val readings = input.lines().mapNotNull { parseReading(it) }
    println(readings.size)
    for (r in readings) {
        println("${r.sensor} ${String.format(Locale.ROOT, "%.2f", toCelsius(r))}")
    }
    println(readings.map { it.unit }.joinToString(""))

    println(table(listOf(listOf("name", "qty"), listOf("apple", "3"), listOf("kiwi", "12"))))

    val text = "the quick brown fox jumps over the lazy dog again and again"
    wrap(text, 16).forEachIndexed { i, l -> println("${i + 1}: [$l]") }

    println("Total: %5d|%-5s|%c".format(42, "ok", 'Z'))
    println("%,d".format(1234567))
    println("%.1e".format(12345.678))
    println("ratio=${"%.3f".format(2.0 / 7)}")
    println("tab\tend".length)
    println("abc".compareTo("abd").coerceIn(-1, 1))
    println("Hello World".lowercase().split(' ').map { it.reversed() })
    println("a,b,,c".split(",").size)
    println("  pad ".trim().padStart(6, '*').padEnd(8, '#'))
    println("x".repeat(3).plus("y").uppercase())
    println("ab\ncd\n".lines())
    println("mississippi".indexOf("ss", startIndex = 3))
    println("mississippi".lastIndexOf('s'))
    println("kotlin".substring(1, 4).capitalize())
    println("Kotlin".startsWith("Ko") && "Kotlin".endsWith("in"))
    println("one two  three".split(" ").filter { it.isNotEmpty() }.map { it.length })
}
