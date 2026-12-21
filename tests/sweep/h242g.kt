val EMAIL = Regex("""[\w.+-]+@([\w-]+\.)+[a-z]{2,}""")
val DATE = Regex("""(\d{4})-(\d{2})-(\d{2})""")
val LOG_LINE = Regex("""^\[(INFO|WARN|ERROR)] (\d{3}) (.*)$""")

data class LogEntry(val level: String, val code: Int, val msg: String)

fun parseLog(line: String): LogEntry? {
    val m = LOG_LINE.find(line) ?: return null
    val (level, code, msg) = m.destructured
    return LogEntry(level, code.toInt(), msg)
}

fun redact(text: String): String = EMAIL.replace(text) { mr ->
    mr.value.substringBefore("@").take(1) + "***@" + mr.value.substringAfter("@")
}

fun validDates(input: List<String>): List<String> = input.filter { DATE.matches(it) }

fun camelToSnake(s: String): String = s
    .replace(Regex("([a-z])([A-Z])"), "$1_$2")
    .lowercase()

fun main() {
    val text = "contact ann.lee@example.org or bob+tag@mail.example.com today"
    println(EMAIL.findAll(text).map { it.value }.toList())
    println(redact(text))
    println(DATE.matches("2026-12-21"))
    println(DATE.matches("21-12-2026"))
    println(validDates(listOf("2026-01-01", "1999-1-1", "2000-02-29")))

    val m = DATE.find("released 2026-03-15, patched 2026-04-02")
    if (m != null) {
        val (y, mo, d) = m.destructured
        println("first: y=$y m=$mo d=$d at ${m.range}")
    }
    println(DATE.replace("2026-03-15", "$3/$2/$1"))

    val lines = listOf("[INFO] 200 started", "[WARN] 301 slow", "garbage", "[ERROR] 500 crash now")
    for (l in lines) println(parseLog(l) ?: "skip: $l")

    println(Regex("\\s+").split("a  b\tc").joinToString("|"))
    println(camelToSnake("CamelCaseWordsHere"))
    println("x1y22z333".split(Regex("\\d+")).filter { it.isNotEmpty() })
    println(Regex("o+").containsMatchIn("hello"))
    println(Regex("l+").find("hello")?.range)
    val counts = Regex("[aeiou]").findAll("programming language").count()
    println("vowels: $counts")
    println(Regex("(\\w)\\1").findAll("bookkeeper committee").map { it.value }.toList())
    println("a,b;c d".split(Regex("[,; ]")))
    println(Regex.escape("1+1=2") + " " + Regex.escape("x.y").length)
    println("tel: 555-0100 / 555-0199".replace(Regex("\\d{3}-(\\d{4})")) { "xxx-${it.groupValues[1]}" })
}
