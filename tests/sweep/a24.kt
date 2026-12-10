// Text processing: splitting, word counts with a sorted report, a tiny CSV parser, and string utilities.
const val SAMPLE = """
name,dept,salary
ann,eng,120
bob,ops,95
cy,eng,130
dee,hr,70
"""

data class Row(val name: String, val dept: String, val salary: Int)

fun parseCsv(text: String): List<Row> {
    val lines = text.trim().lines()
    val header = lines.first().split(',')
    check(header == listOf("name", "dept", "salary")) { "bad header $header" }
    return lines.drop(1).map { line ->
        val cols = line.split(',').map { it.trim() }
        Row(cols[0], cols[1], cols[2].toInt())
    }
}

fun wordFreq(text: String): Map<String, Int> {
    val freq = HashMap<String, Int>()
    for (raw in text.split(' ', '\n', ',', '.')) {
        val w = raw.lowercase().filter { it.isLetter() }
        if (w.isEmpty()) continue
        freq[w] = (freq[w] ?: 0) + 1
    }
    return freq
}

fun titleCase(s: String): String = s.split(' ').joinToString(" ") { w ->
    w.replaceFirstChar { it.uppercase() }
}

fun main() {
    val rows = parseCsv(SAMPLE)
    println(rows.size)
    val perDept = rows.groupingBy { it.dept }.eachCount()
    println(perDept)
    val payroll = rows.sumOf { it.salary }
    println("payroll=$payroll avg=${payroll / rows.size}")
    println(rows.filter { it.salary > 100 }.map { it.name.replaceFirstChar { c -> c.uppercase() } })
    val text = "The cat sat. The dog sat, the end."
    val freq = wordFreq(text)
    val top = freq.entries.sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
    for (e in top.take(3)) println("${e.key}=${e.value}")
    println(titleCase("hello big world"))
    println("  padded  ".trim().length)
    println("a-b-c".split("-", limit = 2))
    println("mississippi".indexOf("ss", 3))
    println("mississippi".lastIndexOf('s'))
    println("kotlin".substring(1, 4).reversed())
    println("abc".compareTo("abd"))
    println("Hello".equals("hello", ignoreCase = true))
    println("x".repeat(3) + "y".padStart(3, '*'))
    println("one two".split(" ").map { it.length })
    println("line1\nline2".lines().size)
    println("%5.1f|%-4s|%03d".format(3.14159, "ab", 7))
    try {
        parseCsv("nam,dept,salary\nx,y,1")
    } catch (e: IllegalStateException) {
        println(e.message)
    }
}
