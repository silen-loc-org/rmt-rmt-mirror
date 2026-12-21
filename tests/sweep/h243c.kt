fun String.isPalindrome(): Boolean {
    val clean = filter { it.isLetterOrDigit() }.lowercase()
    return clean == clean.reversed()
}

val String.wordCount: Int
    get() = trim().split(Regex("\\s+")).count { it.isNotEmpty() }

val List<Int>.spread: Int
    get() = if (isEmpty()) 0 else max() - min()

fun Int.isPrime(): Boolean {
    if (this < 2) return false
    var d = 2
    while (d * d <= this) {
        if (this % d == 0) return false
        d++
    }
    return true
}

fun <T> MutableList<T>.swap(i: Int, j: Int) {
    val tmp = this[i]
    this[i] = this[j]
    this[j] = tmp
}

fun Iterable<Int>.productOrNull(): Long? {
    var acc = 1L
    for (x in this) {
        if (x == 0) return null
        acc *= x
    }
    return acc
}

fun StringBuilder.appendRow(cells: List<String>, width: Int): StringBuilder {
    for (c in cells) append(c.padStart(width)).append('|')
    return append('\n')
}

fun caesar(s: String, shift: Int): String = buildString {
    for (ch in s) {
        when (ch) {
            in 'a'..'z' -> append('a' + ((ch - 'a' + shift) % 26 + 26) % 26)
            in 'A'..'Z' -> append('A' + ((ch - 'A' + shift) % 26 + 26) % 26)
            else -> append(ch)
        }
    }
}

fun histogram(text: String): String {
    val counts = text.lowercase().filter { it in 'a'..'z' }.groupingBy { it }.eachCount()
    return buildString {
        for (c in counts.keys.sorted()) {
            if (counts.getValue(c) >= 2) append(c).append(':').append("*".repeat(counts.getValue(c))).append(' ')
        }
    }.trimEnd()
}

fun main() {
    val samples = listOf("A man, a plan, a canal: Panama", "hello", "No 'x' in Nixon")
    for (s in samples) println("${s.isPalindrome()} ${s.length}")
    println("  the quick   brown\tfox ".wordCount)
    println(listOf(3, 9, -2, 7).spread)
    println(emptyList<Int>().spread)
    println((1..30).filter { it.isPrime() })
    println(97.isPrime().toString() + " " + 91.isPrime())

    val letters = mutableListOf('d', 'a', 'c', 'b')
    letters.swap(0, 3)
    letters.swap(1, 2)
    println(letters.joinToString(""))

    println(listOf(2, 3, 4).productOrNull())
    println(listOf(2, 0, 4).productOrNull())

    val sb = StringBuilder()
    sb.appendRow(listOf("id", "name", "qty"), 6)
    sb.appendRow(listOf("1", "bolt", "250"), 6)
    print(sb)
    println(sb.length)

    println(caesar("Hello, World! xyz", 3))
    println(caesar(caesar("Round Trip", 11), -11))
    println(histogram("Mississippi river"))

    val csv = "name=Ada;year=1815;name=Grace;year=1906"
    val rows = csv.split(';').map { it.split('=') }.filter { it.size == 2 }
    println(rows.groupBy({ it[0] }, { it[1] }))
    println("%-6s|%5.2f|%04d".format("pi", Math.PI, 42))
    println("ab".padEnd(5, '.') + "cd".padStart(4, '-'))
    val regex = Regex("(\\d+)-(\\d+)")
    val m = regex.find("ranges: 10-20, 3-4")
    println(m?.groupValues)
    println(regex.findAll("1-2 33-44 555-6").map { it.groupValues[2].toInt() }.toList())
    println("a1b22c333".replace(Regex("\\d+")) { r -> "<${r.value.length}>" })
    println("CamelCaseString".split(Regex("(?=[A-Z])")).filter { it.isNotEmpty() })
}
