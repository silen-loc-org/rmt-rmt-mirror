fun bits(n: Int): String = Integer.toBinaryString(n).padStart(8, '0')

fun popcount(x: Long): Int {
    var v = x
    var c = 0
    while (v != 0L) {
        v = v and (v - 1)
        c++
    }
    return c
}

fun reverseBits8(b: Int): Int {
    var out = 0
    var v = b
    repeat(8) {
        out = (out shl 1) or (v and 1)
        v = v ushr 1
    }
    return out
}

fun isPowerOfTwo(n: Int): Boolean = n > 0 && (n and (n - 1)) == 0

fun grayCode(n: Int): Int = n xor (n shr 1)

fun mix64(seed: Long): Long {
    var h = seed
    h = h xor (h ushr 33)
    h *= -0x4b47d5b1a7c2d3e1L
    h = h xor (h ushr 29)
    return h
}

fun avg(a: Double, b: Double): Double = (a + b) / 2.0

fun compound(principal: Double, rate: Double, years: Int): Double {
    var p = principal
    repeat(years) { p *= 1.0 + rate }
    return p
}

fun roundTo(x: Double, places: Int): Double {
    var m = 1.0
    repeat(places) { m *= 10.0 }
    return Math.round(x * m) / m
}

fun main() {
    println(bits(5 shl 2))
    println(bits(0xF0 shr 3))
    println(bits(-8 ushr 28))
    println(bits(0b1011 and 0b0110))
    println(bits(0b1011 or 0b0110))
    println(bits(0b1011 xor 0b0110))
    println(bits(0b1011.inv() and 0xFF))
    println(popcount(255L) + popcount(-1L) + popcount(1L shl 40))
    println(reverseBits8(0b00000110))
    println((1..10).filter { isPowerOfTwo(it) })
    println((0..7).map { grayCode(it) })
    println(mix64(42L))
    println(mix64(-1L) ushr 60)
    println(Long.MAX_VALUE + 1 == Long.MIN_VALUE)
    println(Int.MAX_VALUE * 2)
    println(1L shl 63 shr 63)
    println(-1 ushr 1)
    println(7 / 2 * 2.0)
    println(7 / 2.0)
    println(avg(3.0, 4.5))
    println(compound(1000.0, 0.05, 3))
    println(roundTo(2.0 / 3.0, 4))
    println(roundTo(-1.25, 1))
    println(Math.floorMod(-7L, 3L))
    println(Math.abs(Long.MIN_VALUE))
    println(0.1 + 0.2)
    println(1.0 / 0.0)
    println(-1.0 / 0.0 < 0)
    println(Double.NaN == Double.NaN)
    println(3.0f * 1.1f)
    println(1e10.toInt())
    println(2.9.toLong() + (-2.9).toLong())
    println(java.lang.Long.numberOfTrailingZeros(4096L))
    println(java.lang.Integer.reverse(1) ushr 28)
    println(Long.MIN_VALUE / -1L)
    println(5L.coerceAtMost(3L) * 2)
    println(maxOf(1.5, 2.5f.toDouble()))
    println(String.format("%08.3f|%x|%o", 3.14159, 255, 8))
}
