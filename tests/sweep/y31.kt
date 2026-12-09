// Long and Int arithmetic: overflow, exact operations, bit shifts, radix strings, and conversions.
fun checkedMul(a: Long, b: Long): String = try {
    "ok ${Math.multiplyExact(a, b)}"
} catch (e: ArithmeticException) {
    "overflow: ${e.message}"
}

fun main() {
    println(Int.MAX_VALUE + 1)
    println(Long.MAX_VALUE + 1L == Long.MIN_VALUE)
    println(checkedMul(3_000_000_000L, 3))
    println(checkedMul(4_000_000_000L, 4_000_000_000L))
    println(1 shl 10 or 3)
    println(-16 shr 2)
    println(-16 ushr 28)
    println(0xFF and 0x0F xor 0x3)
    println((1L shl 40).toString(2).length)
    println(255.toString(16) + " " + (-255).toString(36))
    println("7fffffff".toLong(16).toInt())
    println(3_000_000_000L.toInt())
    println(300.toByte())
    println((-1).toUInt())
    println(Long.MIN_VALUE / -1)
    println(Int.MIN_VALUE % -1)
    println(17 / 5 * 5 + 17 % 5)
    println(-17 / 5 * 5 + -17 % 5)
    println(Math.floorMod(-17L, 5L))
    println(java.lang.Long.bitCount(255L) + Integer.highestOneBit(100))
    println(Integer.numberOfTrailingZeros(64))
    var h = 0L
    for (i in 1..50) h = h * 31 + i
    println(h)
    var acc = 1
    repeat(40) { acc *= 3 }
    println(acc)
    println(5.coerceAtLeast(9) - 10.coerceAtMost(-2))
    println(Long.MAX_VALUE.toDouble() > 9.2e18)
    println(1_000_000 * 1_000_000)
    println(1_000_000L * 1_000_000)
    println(Int.SIZE_BYTES + Long.SIZE_BITS)
}
