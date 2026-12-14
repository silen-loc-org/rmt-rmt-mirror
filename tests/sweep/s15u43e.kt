// Chars mapped to their codes through an inline lambda whose value is `Char.code` (row 15u43e).
fun codes(s: String): List<Int> = s.map { it.code }

fun sumCodes(s: String): Int = s.map { it.code }.sum()

fun main() {
    val c = codes("AZaz09")
    println(c)
    println(sumCodes("ab"))
    println(c.map { it + 1 })
}
