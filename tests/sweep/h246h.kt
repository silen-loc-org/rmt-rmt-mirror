fun caesar(s: String, shift: Int): String = buildString {
    for (ch in s) {
        val out = when (ch) {
            in 'a'..'z' -> 'a' + (ch - 'a' + shift).mod(26)
            in 'A'..'Z' -> 'A' + (ch - 'A' + shift).mod(26)
            else -> ch
        }
        append(out)
    }
}

fun checksum(s: String): Int {
    var h = 0
    for (c in s) h = h * 31 + c.code
    return h
}

fun factorial(n: Int): Long {
    var r = 1L
    for (i in 2..n) r *= i
    return r
}

fun Double.pow2(): Double = this * this

fun main() {
    val name = "Ann"
    val n = 3
    println("Hello, $name! You have ${n * 2} new ${if (n == 1) "message" else "messages"}.")
    println("nested: ${"inner ${name.lowercase()} ${n + 1}"} end")
    println("escapes: tab[\t] quote[\"] dollar[\$] backslash[\\] unicode[A]")
    println("raw-ish: \${name} stays literal")
    println("braces: {$name} and {${n}}")
    val map = mapOf("k" to listOf(1, 2, 3))
    println("size=${map["k"]?.size} first=${map["k"]?.first()} missing=${map["z"]?.size ?: "none"}")
    println(
        """multi
        |  line $name
        |end""".trimMargin()
    )

    println(caesar("Hello, World!", 3))
    println(caesar("xyz", -2))
    println(caesar(caesar("Round Trip", 7), -7))

    val c = 'A'
    println(c + 1)
    println((c + 1).code)
    println(c.code.toChar())
    println('7' - '0')
    println('7'.digitToInt() * 6)
    println(Char(98))
    println('a'.code.shl(2))
    println(65.toChar().toString() + 'z'.uppercaseChar())

    val big = Int.MAX_VALUE
    println(big + 1)
    println(big * 2)
    println(Int.MIN_VALUE - 1)
    println(-Int.MIN_VALUE)
    println((big.toLong() + 1) * 2)
    println(big.toLong() * big)
    println(1L shl 40)
    println(1 shl 33)
    println(factorial(20))
    println(factorial(21))
    println(checksum("kotlin rules"))
    println(checksum("a longer string that overflows the int range for sure"))
    println(Long.MAX_VALUE / 3 - Long.MIN_VALUE / 7)
    println(-7 / 2)
    println(-7 % 3)
    println((-7).mod(3))
    println(7L.floorDiv(-2L))
    println(255.toByte())
    println(200.toByte().toInt())
    println(70000.toShort())
    println(0xFF xor 0x0F)
    println(-1 ushr 28)

    val price = 12.3456
    println("%.2f".format(price))
    println("%8.3f|".format(-price))
    println("%05d|%-5s|%x".format(42, "ab", 255))
    println(String.format("%.0f %.1f", 2.5, 0.05))
    println(1.0 / 3)
    println(2.0.pow2())
    println(1e21)
    println(1.0e-5 * 3)
    println(100.0 / 0.0)
    println((0.1 + 0.2).toString().length)
    println(3.7.toInt() + (-3.7).toInt())
    println(Math.round(2.5) + Math.round(-2.5))
    println(7.0.rem(2.5))
}
