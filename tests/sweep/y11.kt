// Strings: templates with expressions, buildString, split, padStart, regex, and formatting.
fun tableRow(cols: List<String>, width: Int): String = buildString {
    append('|')
    for (c in cols) {
        append(' ')
        append(c.padEnd(width))
        append(" |")
    }
}

fun main() {
    val name = "Kotlin"
    val version = 2
    println("Hello, $name $version! ${name.length * version} chars")
    println("$name's first: ${name[0]}, last: ${name.last()}")
    println(buildString {
        for (i in 1..3) append(i).append(if (i < 3) "-" else "")
        appendLine("!")
        append("done")
    })
    println(tableRow(listOf("id", "name", "score"), 6))
    println("42".padStart(5, '0') + " " + "x".padEnd(3, '.') + "|")
    val csv = "a, b,,c ,  d"
    println(csv.split(",").map { it.trim() })
    println(csv.split(",").map { it.trim() }.filter { it.isNotEmpty() }.joinToString("+"))
    val text = "order 66 shipped on 2026-12-09, order 7 pending"
    val digits = Regex("\\d+").findAll(text).map { it.value.toInt() }.toList()
    println(digits)
    println(Regex("order (\\d+)").findAll(text).map { it.groupValues[1] }.joinToString(" "))
    println(text.replace(Regex("\\d{4}-\\d{2}-\\d{2}"), "DATE"))
    println("kotlin".reversed().capitalize())
    println("Mississippi".indexOf("ss", startIndex = 3))
    println("a-b-c".substringAfterLast('-') + "a-b-c".substringBefore('-'))
    println("%5.1f|%-4s|%03d".format(3.14159, "ab", 7))
    println("tab\tquote\"dollar\$ ${'$'}".length)
    println("line1\nline2".lines().map { it.length })
    println("abc".repeat(2).uppercase().contains("CA"))
    println("""raw ${name} \n stays""".trimIndent())
}
