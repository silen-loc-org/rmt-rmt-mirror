// String parsing and report formatting: split, substring, padStart, format, Char classification.
data class Record(val id: Int, val label: String, val weight: Double)

fun parseLine(line: String): Record? {
    val parts = line.split(";")
    if (parts.size != 3) return null
    val id = parts[0].trim().toIntOrNull() ?: return null
    val label = parts[1].trim()
    val weight = parts[2].trim().toDoubleOrNull() ?: return null
    return Record(id, label, weight)
}

fun initials(name: String): String {
    val sb = StringBuilder()
    var startWord = true
    for (c in name) {
        if (c.isWhitespace()) {
            startWord = true
        } else {
            if (startWord && c.isLetter()) sb.append(c.uppercaseChar())
            startWord = false
        }
    }
    return sb.toString()
}

fun classify(s: String): String {
    val letters = s.count { it.isLetter() }
    val digits = s.count { it.isDigit() }
    val other = s.length - letters - digits
    return when {
        s.isEmpty() -> "empty"
        digits == 0 && letters > 0 -> "alpha"
        letters == 0 && digits > 0 -> "numeric"
        other > 0 -> "mixed"
        else -> "unknown"
    }
}

fun truncateAt(s: String, max: Int): String =
    if (s.length <= max) s else s.substring(0, max - 3) + "..."

fun main() {
    val input = listOf(
        "1; alpha beta ;2.5",
        "2;gamma;x",
        " 3 ; delta epsilon zeta ; 10.25",
        "4;eta;0.125",
        "bad line",
        "5; theta iota ;7"
    )
    val records = input.mapNotNull { parseLine(it) }
    println("parsed ${records.size} of ${input.size}")
    for (r in records) {
        val tag = initials(r.label)
        val id = r.id.toString().padStart(3, '0')
        println("$id | ${r.label.padEnd(20, '.')} | $tag | ${"%.2f".format(r.weight)}")
    }
    val total = records.sumOf { it.weight }
    println("total=${"%.3f".format(total)} max=${records.maxOf { it.weight }}")
    for (s in listOf("abc", "123", "a1", "", "a-b")) {
        println("'$s' -> ${classify(s)}")
    }
    val joined = records.joinToString(" / ") { it.label }
    println(truncateAt(joined, 20))
    println(truncateAt("short", 20))
    val digitsOnly = input.joinToString("") { line -> line.filter { it.isDigit() } }
    println("digits=${digitsOnly.length} first=${digitsOnly.firstOrNull()}")
    val firstWord = input[0].substringAfter(";").substringBefore(";").trim().split(" ").first()
    println(firstWord.uppercase())
    val upperCount = input.sumOf { line -> line.count { it.isUpperCase() } }
    println("upper=$upperCount")
    val widths = input.map { it.length }
    println(widths.joinToString(",", prefix = "[", postfix = "]"))
    val ratio = records.count { it.weight > 1.0 }.toDouble() / records.size
    println("ratio=${"%.1f".format(ratio * 100)}%")
}
