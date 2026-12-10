// Numeric checks: Char arithmetic and codes, Int/Long conversions, overflow detection with explicit checks,
// a checksum routine (Luhn) with a when over remainders, a base converter, and an Int range sum via reduce.
fun luhn(digits: String): Boolean {
    var sum = 0
    var double = false
    for (ch in digits.reversed()) {
        require(ch.isDigit()) { "not a digit: $ch" }
        var d = ch - '0'
        if (double) {
            d *= 2
            if (d > 9) d -= 9
        }
        sum += d
        double = !double
    }
    return sum % 10 == 0
}

fun toBase(n: Long, base: Int): String {
    require(base in 2..36) { "base $base" }
    if (n == 0L) return "0"
    val digits = "0123456789abcdefghijklmnopqrstuvwxyz"
    var x = if (n < 0) -n else n
    val sb = StringBuilder()
    while (x > 0) {
        sb.append(digits[(x % base).toInt()])
        x /= base
    }
    if (n < 0) sb.append('-')
    return sb.reverse().toString()
}

fun checkedAdd(a: Int, b: Int): Int? {
    val s = a.toLong() + b.toLong()
    return if (s > Int.MAX_VALUE || s < Int.MIN_VALUE) null else s.toInt()
}

fun caesar(text: String, shift: Int): String = text.map { ch ->
    when (ch) {
        in 'a'..'z' -> 'a' + (ch - 'a' + shift).mod(26)
        in 'A'..'Z' -> 'A' + (ch - 'A' + shift).mod(26)
        else -> ch
    }
}.joinToString("")

fun grade(score: Int): Char = when (score / 10) {
    10, 9 -> 'A'
    8 -> 'B'
    7 -> 'C'
    6 -> 'D'
    else -> 'F'
}

fun main() {
    println(luhn("79927398713"))
    println(luhn("79927398710"))
    println(luhn("4539578763621486"))
    try {
        luhn("12a4")
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    println(toBase(255, 16) + " " + toBase(255, 2) + " " + toBase(-35, 36))
    println(toBase(0, 7))
    try {
        toBase(5, 1)
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    println(checkedAdd(Int.MAX_VALUE, 1))
    println(checkedAdd(-5, 10))
    println(Int.MAX_VALUE + 1 == Int.MIN_VALUE)
    println(('a' + 2) to ('z' - 'a'))
    println('A'.code + 1)
    println(Char(66))
    println(caesar("Hello, World!", 3))
    println(caesar(caesar("abc xyz", 5), -5))
    println("ABCDEFGHIJ".map { grade(it.code * 10 - 600) }.joinToString(""))
    println(grade(95) to grade(100) to grade(59))
    println(1_000_000_007L * 1_000L)
    println((1..20).map { it.toLong() }.reduce { a, b -> a * b })
    println(-17 % 5 to -17 / 5)
    println(5.toLong() shl 40)
    println(3.7.toInt() + (-3.7).toInt())
    println(Math.floorMod(-17, 5))
    println(255.toByte() + 1)
}
