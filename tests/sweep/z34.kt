// Radix conversions: toString(radix) on Int and Long (including MIN_VALUE and a negative), parsing with radix,
// Character.digit over a Long's digits, Character.forDigit, String.format of hex, and toIntOrNull with radix.
fun digitsSum(n: Long, radix: Int): Int = n.toString(radix).sumOf { Character.digit(it, radix) }

fun main() {
    println(255.toString(16))
    println(255.toString(2))
    println((-255).toString(16))
    println(Long.MAX_VALUE.toString(36))
    println(Long.MIN_VALUE.toString(7))
    println("ff".toInt(16) + "101".toInt(2))
    println("zz".toLong(36))
    println(java.lang.Long.toBinaryString(10L))
    println(Integer.toOctalString(64))
    println(digitsSum(9_999_999_999L, 10))
    println(digitsSum(255, 16).toLong())
    println(1234.toString().reversed().toInt() + 1)
    println("-0x1F".removePrefix("-0x").toInt(16))
    println(12.toString(5).length)
    println("7fffffff".toLong(16).toInt())
    println(Integer.parseInt("-101", 2))
    println(Character.forDigit(11, 16))
    println(0xff.toString(radix = 8))
    println("bad".toIntOrNull(16))
    println(String.format("%08x", 48879))
    println((1L shl 40).toString(16).uppercase())
    println((-1).toUInt().toString(2).length)
}
