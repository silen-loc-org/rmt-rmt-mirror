// String split with several delimiters, substring and substringBefore/After, split with a regex, joinToString with
// prefix/postfix and a transform, padStart/padEnd with a fill char, format, chunked, lastIndexOf with a start index.
data class Row(val id: Int, val score: Double, val tag: Char)

fun main() {
    val text = "alpha,beta;;gamma,  delta"
    println(text.split(",", ";").filter { it.isNotBlank() }.map { it.trim() })
    println(text.substring(6, 10))
    println(text.substring(text.indexOf('g')))
    println(text.split(';').size)
    println(text.split(Regex("[,;]+")).joinToString("|") { it.take(3) })
    val rows = listOf(Row(7, 3.5, 'a'), Row(42, -1.25, 'z'), Row(100, 0.0, 'M'))
    println(rows.joinToString(separator = " / ", prefix = "<", postfix = ">") {
        "${it.id.toString().padStart(4, '0')}:${it.score}"
    })
    println(rows.joinToString { it.tag.toString() + it.id })
    println(rows.map { it.id.toString().padEnd(5, '.') + "|" })
    println("x".padStart(3, '-') + "y".padEnd(3) + "|")
    println("abc".padStart(2))
    println("a-b-c".split("-", limit = 2))
    println("Hello".substring(1, 1).isEmpty())
    println("%5.2f|%-4d|".format(3.14159, 42))
    println("hello".chunked(2).joinToString("+"))
    println("kotlin".substringBefore('l') + "/" + "kotlin".substringAfterLast('i'))
    println("a1b22c333".filter { it.isDigit() }.sumOf { it - '0' })
    println("mississippi".lastIndexOf("ss") + "mississippi".indexOf("ss", 3))
    println("tab\tsep".split('\t').last().uppercase())
    println(rows.sumOf { it.score }.toString().padStart(8, '*'))
}
