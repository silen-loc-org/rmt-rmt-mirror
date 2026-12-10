// Roman numerals both ways, with a table of symbol values, when ranges, and validation errors.
private val TABLE = listOf(
    1000 to "M", 900 to "CM", 500 to "D", 400 to "CD",
    100 to "C", 90 to "XC", 50 to "L", 40 to "XL",
    10 to "X", 9 to "IX", 5 to "V", 4 to "IV", 1 to "I",
)

private val VALUES = mapOf('I' to 1, 'V' to 5, 'X' to 10, 'L' to 50, 'C' to 100, 'D' to 500, 'M' to 1000)

class RomanError(val input: String) : Exception("bad roman: $input")

fun toRoman(n: Int): String {
    require(n in 1..3999) { "out of range: $n" }
    var rest = n
    val sb = StringBuilder()
    for ((value, sym) in TABLE) {
        while (rest >= value) {
            sb.append(sym)
            rest -= value
        }
    }
    return sb.toString()
}

fun fromRoman(s: String): Int {
    if (s.isEmpty()) throw RomanError(s)
    var total = 0
    for (i in s.indices) {
        val v = VALUES[s[i]] ?: throw RomanError(s)
        val next = if (i + 1 < s.length) VALUES[s[i + 1]] ?: 0 else 0
        total += if (v < next) -v else v
    }
    if (toRoman(total) != s) throw RomanError(s)
    return total
}

fun kindOf(n: Int): String = when (n) {
    in 1..9 -> "units"
    in 10..99 -> "tens"
    in 100..999 -> "hundreds"
    in 1000..3999 -> "thousands"
    else -> "invalid"
}

fun main() {
    for (n in listOf(1, 4, 9, 14, 40, 90, 400, 1994, 2024, 3999)) {
        val r = toRoman(n)
        println("$n -> $r -> ${fromRoman(r)} (${kindOf(n)})")
    }
    for (bad in listOf("IIII", "IC", "", "ABC")) {
        try {
            println(fromRoman(bad))
        } catch (e: RomanError) {
            println(e.message)
        }
    }
    try {
        toRoman(4000)
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    val sum = listOf("X", "XX", "XXX").sumOf { fromRoman(it) }
    println(sum)
    println(TABLE.sumOf { it.first })
    println(VALUES.values.max())
}
