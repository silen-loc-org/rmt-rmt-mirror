// Bit operations: and/or/xor/inv, shl/shr/ushr on Int and Long including shift counts past the width,
// masks built in a loop, bitCount, and infix chains of shl and or.
fun bits(x: Int): String = Integer.toBinaryString(x)

fun main() {
    val a = 0b1011_0110
    val b = 0x0F
    println(a and b)
    println(a or b)
    println(a xor b)
    println(a.inv())
    println(a shl 3)
    println(a shr 2)
    println(-a ushr 1)
    println(1 shl 33)
    println(1 shl -1)
    println(1L shl 33)
    println(-1L ushr 60)
    println((-1L shr 62) and 0xFFL)
    println(0xFFFF_FFFFL xor 0xF0F0L)
    println(0xAB.inv() and 0xFF)
    println(bits(a shl 24))
    var mask = 0
    for (i in 0..31 step 4) mask = mask or (1 shl i)
    println(mask)
    println(Integer.bitCount(mask))
    val flags: Long = 1L shl 63
    println(flags)
    println(flags.inv())
    println((flags or 5L) and 7L)
    println(Integer.bitCount(a))
    println(a.toLong() shl 40 or 1L)
    println(b shl a and 0xFFFF)
}
