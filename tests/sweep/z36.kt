// buildString with a loop, a StringBuilder chain of mixed primitive appends, insert and setLength,
// reverse, setCharAt and deleteCharAt, appendLine, and apply on a StringBuilder.
fun render(rows: List<Pair<String, Int>>): String = buildString {
    append("[")
    for ((i, r) in rows.withIndex()) {
        if (i > 0) append(", ")
        append(r.first).append('=').append(r.second)
    }
    append(']')
}

fun main() {
    println(render(listOf("a" to 1, "bb" to -2)))
    val sb = StringBuilder()
    sb.append(1).append('x').append(2L).append(3.5).append(true).append(4.0f)
    println(sb)
    sb.insert(0, 'Q').setLength(5)
    println(sb.toString())
    sb.reverse()
    println(sb)
    val chars = StringBuilder("hello")
    chars.setCharAt(0, 'H')
    chars.setCharAt(4, '!')
    println(chars.deleteCharAt(1).toString())
    println(chars.length)
    val built = buildString {
        for (c in 'a'..'e') append(c.code)
        appendLine()
        append(listOf(1L, 2L).sum())
    }
    println(built)
    println(buildString { repeat(3) { append(it * 1.5) } })
    val sb2 = StringBuilder().apply {
        append("x")
        append(9 * 9)
    }
    println(sb2.indexOf("8"))
    println(sb2.substring(1))
    println(sb2.insert(1, 2.5f).toString())
}
