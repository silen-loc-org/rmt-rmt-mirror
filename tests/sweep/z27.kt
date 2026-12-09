// Long arithmetic: overflow wrap, constant folding of overflowing expressions, toInt/toShort/toUInt conversions,
// negative division and remainder, a LongArray with getOrElse, and a factorial that overflows.
fun mix(a: Long, b: Int): Long = a * b + (a shr 3) - b.toLong()

fun main() {
    val big = Long.MAX_VALUE
    println(big + 1)
    println(Long.MIN_VALUE - 1)
    println(big / -1)
    println(mix(1L shl 40, 3))
    println(mix(-7L, 1000000))
    println(big.toInt())
    println(3_000_000_000L.toInt())
    println((-1L).toUInt())
    println(65537L.toShort())
    println(1L.toDouble() / 3)
    println(10_000_000_000L % 7L)
    println(-10_000_000_000L % 7L)
    println(-10_000_000_000L / 7L)
    val acc = LongArray(3)
    for (i in 0 until 3) acc[i] = acc.getOrElse(i - 1) { 1L } * (i + 1_000_000_000L)
    println(acc.toList())
    var f = 1L
    for (i in 1..25) f *= i
    println(f)
    println(java.lang.Long.bitCount(f) + java.lang.Long.numberOfLeadingZeros(f))
    println(java.lang.Long.toHexString(f))
    println(Long.MIN_VALUE * -1L)
}
