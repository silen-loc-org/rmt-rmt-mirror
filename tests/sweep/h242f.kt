fun formatTable(rows: List<Pair<String, Double>>): String {
    val sb = StringBuilder()
    for ((name, value) in rows) {
        sb.append(name.padEnd(10, '.'))
        sb.append(String.format("%8.2f", value))
        sb.append(System.lineSeparator())
    }
    return sb.toString()
}

fun commaGroup(n: Long): String {
    val digits = n.toString().reversed()
    val sb = StringBuilder()
    for ((i, ch) in digits.withIndex()) {
        if (i > 0 && i % 3 == 0) sb.insert(0, ',')
        sb.insert(0, ch)
    }
    return sb.toString()
}

fun parseCsvLine(line: String): List<String> = line.split(",").map { it.trim() }

fun main() {
    val sb = StringBuilder("world")
    sb.insert(0, "hello ")
    sb.append('!')
    println(sb)
    sb.reverse()
    println(sb)
    sb.setLength(0)
    println("len=${sb.length} empty=${sb.isEmpty()}")

    println(commaGroup(1234567))
    println(commaGroup(999))
    print(formatTable(listOf("apples" to 3.5, "kiwi" to 12.125)))

    val fields = parseCsvLine(" alpha , beta,  gamma ")
    println(fields)
    println("x".padStart(4, '0') + "|" + "42".padStart(5) + "|")

    val s = "  kotlin rocks  "
    println("[${s.trim()}] [${s.trimStart()}] [${s.trimEnd()}]")
    println(s.substring(2, 8).uppercase())
    println("a-b--c".split("-"))
    println("a-b--c".split("-").filter { it.isNotEmpty() })
    println("key=value=more".substringBefore("=") + " / " + "key=value=more".substringAfterLast("="))
    println(String.format("%05d|%-6s|%x", 42, "ok", 255))
    println("%.3f".format(Math.PI))
    println("one two  three".split(" ").size)
    println("abc".repeat(2).indexOf("ca"))

    val built = StringBuilder().apply {
        for (i in 1..3) append(i).append(';')
    }
    println(built.deleteCharAt(5))
    println(StringBuilder("racecar").reverse().toString() == "racecar")
    val wrapped = "the quick brown fox jumps".chunked(10).joinToString("\n") { it.trimEnd() }
    println(wrapped)
    println("Tab\tEnd".length to "x".compareTo("y"))
}
