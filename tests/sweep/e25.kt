// Extension functions and properties on String, List, Int and a user class: a text-statistics toolkit
// with extension properties that compute from receiver state, infix extension functions, and generic
// extensions with a bounded type parameter, all used from main.
class Paragraph(val text: String) {
    val words: List<String> get() = text.split(Regex("\\s+")).filter { it.isNotEmpty() }
}

val String.vowelCount: Int get() = count { it.lowercaseChar() in "aeiou" }

val String.isPalindrome: Boolean
    get() {
        val letters = filter { it.isLetter() }.lowercase()
        return letters == letters.reversed()
    }

val Paragraph.longest: String? get() = words.maxByOrNull { it.length }

fun String.capitalizeWords(): String = split(' ').joinToString(" ") { w ->
    if (w.isEmpty()) w else w[0].uppercaseChar() + w.substring(1)
}

infix fun String.repeatedTimes(n: Int): String = buildString {
    repeat(n) { append(this@repeatedTimes) }
}

fun List<Int>.median(): Double? {
    if (isEmpty()) return null
    val s = sorted()
    val mid = s.size / 2
    return if (s.size % 2 == 1) s[mid].toDouble() else (s[mid - 1] + s[mid]) / 2.0
}

fun <T : Comparable<T>> List<T>.clampAll(lo: T, hi: T): List<T> = map { x ->
    when {
        x < lo -> lo
        x > hi -> hi
        else -> x
    }
}

fun Int.isPrime(): Boolean {
    if (this < 2) return false
    var d = 2
    while (d * d <= this) {
        if (this % d == 0) return false
        d++
    }
    return true
}

val Int.squared: Int get() = this * this

fun main() {
    val p = Paragraph("the quick  brown fox\tjumps over the lazy dog")
    println(p.words.size)
    println(p.longest)
    println("Education".vowelCount)
    println("A man, a plan, a canal: Panama".isPalindrome)
    println("rmt".isPalindrome)
    println("hello big world".capitalizeWords())
    println("ab" repeatedTimes 3)
    println(listOf(5, 1, 4, 2).median())
    println(listOf(5, 1, 4, 2, 9).median())
    println(emptyList<Int>().median())
    println(listOf(1, 15, -4, 8).clampAll(0, 10))
    println(listOf("b", "z", "m").clampAll("c", "n"))
    println((1..20).filter { it.isPrime() })
    println(7.squared + 3.squared)
    println(p.text.vowelCount + p.words.last().vowelCount)
    val words = p.words.map { it.capitalizeWords() }
    println(words.take(3))
}
