// A tokenizer for a log format: labelled loops over lines and fields, Char classification, a
// fixed-state parser with when over an enum, a Map of counts in insertion order, and string templates.
enum class Level { DEBUG, INFO, WARN, ERROR }

data class Record(val time: Int, val level: Level, val module: String, val message: String)

class LogParseError(val line: Int, val column: Int, detail: String) : Exception("line $line col $column: $detail")

val levels: Map<String, Level> = Level.entries.associateBy { it.name }

fun parseLine(lineNo: Int, text: String): Record {
    val fields = ArrayList<String>()
    val current = StringBuilder()
    var inQuotes = false
    for ((col, ch) in text.withIndex()) {
        when {
            ch == '"' -> inQuotes = !inQuotes
            ch == '|' && !inQuotes -> {
                fields.add(current.toString().trim())
                current.clear()
            }
            else -> current.append(ch)
        }
        if (col == text.length - 1 && inQuotes) throw LogParseError(lineNo, col, "open quote")
    }
    fields.add(current.toString().trim())
    if (fields.size != 4) throw LogParseError(lineNo, text.length, "expected 4 fields, got ${fields.size}")
    val time = fields[0].toIntOrNull() ?: throw LogParseError(lineNo, 0, "bad time '${fields[0]}'")
    val level = levels[fields[1].uppercase()] ?: throw LogParseError(lineNo, 0, "bad level ${fields[1]}")
    return Record(time, level, fields[2], fields[3])
}

fun main() {
    val raw = """
        100 | info | net | "connected to host"
        105 | debug | net | "bytes=512"
        110 | WARN | disk | "usage 91%"
        111 | error | disk | "write | failed"
        abc | info | net | "bad time"
        120 | fatal | core | "unknown level"
        130 | info | core | "open "quote
        140 | info | core
        150 | error | net | "timeout after 30s"
    """.trimIndent().lines()

    val records = mutableListOf<Record>()
    val errors = mutableListOf<String>()
    outer@ for ((i, line) in raw.withIndex()) {
        if (line.isBlank()) continue@outer
        try {
            records.add(parseLine(i + 1, line.trim()))
        } catch (e: LogParseError) {
            errors.add(e.message ?: "?")
            if (e.line > 8) break@outer
        }
    }
    records.forEach { println("${it.time} ${it.level.name.padEnd(5)} ${it.module}: ${it.message}") }
    errors.forEach { println("skip: $it") }

    val perLevel = LinkedHashMap<Level, Int>()
    for (r in records) perLevel[r.level] = (perLevel[r.level] ?: 0) + 1
    println(perLevel)
    val byModule = records.groupBy { it.module }.mapValues { (_, rs) -> rs.map { it.time } }
    println(byModule)
    val worst = records.maxByOrNull { it.level.ordinal }
    println("worst=${worst?.message} at ${worst?.time}")
    val digits = records.flatMap { r -> r.message.filter { it.isDigit() }.toList() }
    println("digits=${digits.size} first=${digits.firstOrNull()}")
    println(records.count { it.level >= Level.WARN })
    println(Level.valueOf("INFO").compareTo(Level.ERROR))
}
