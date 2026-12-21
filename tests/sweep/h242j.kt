fun popCount(x: Long): Int {
    var v = x
    var count = 0
    while (v != 0L) {
        v = v and (v - 1)
        count++
    }
    return count
}

tailrec fun gcd(a: Long, b: Long): Long = if (b == 0L) a else gcd(b, a % b)

fun powMod(base: Long, exp: Long, mod: Long): Long {
    var result = 1L
    var b = base % mod
    var e = exp
    while (e > 0) {
        if ((e and 1L) == 1L) result = result * b % mod
        b = b * b % mod
        e = e shr 1
    }
    return result
}

fun fnv1a(s: String): Long {
    var h = -3750763034362895579L
    for (ch in s) {
        h = h xor ch.code.toLong()
        h *= 1099511628211L
    }
    return h
}

fun toBits(x: Int): String = (31 downTo 0).map { i -> if (((x shr i) and 1) == 1) '1' else '0' }.joinToString("")

fun main() {
    println("popcount: ${popCount(0b1011_0110L)} ${popCount(-1L)}")
    println("gcd: ${gcd(1071L, 462L)} ${gcd(17L, 5L)}")
    println("powMod: ${powMod(2L, 62L, 1_000_000_007L)} ${powMod(3L, 200L, 13L)}")
    println("fnv: ${fnv1a("")} ${fnv1a("kotlin")}")

    println("int overflow: ${Int.MAX_VALUE + 1} ${Int.MIN_VALUE - 1}")
    println("long overflow: ${Long.MAX_VALUE * 2} ${Long.MIN_VALUE / -1L}")
    println("mul wrap: ${100000 * 100000} ${100000L * 100000L}")
    println("neg div/rem: ${-7 / 2} ${-7 % 3} ${7 % -3} ${(-7).mod(3)} ${(-7).rem(3)}")
    println("shifts: ${1 shl 31} ${1L shl 40} ${-1 ushr 28} ${-16 shr 2} ${-16 ushr 2}")
    println("bits: ${5 and 3} ${5 or 3} ${5 xor 3} ${5.inv()} ${0xFF xor 0x0F}")
    println(toBits(10))
    println(toBits(-2))

    val d = 0.1 + 0.2
    println("double: $d ${d == 0.3} ${kotlin.math.abs(d - 0.3) < 1e-9}")
    println("div zero: ${1.0 / 0} ${-1.0 / 0} ${0.0 / 0.0 == 0.0 / 0.0}")
    println("float mod: ${7.5 % 2} ${-7.5 % 2} ${1e300 * 1e10}")
    println("long to int: ${(1L shl 33 or 7L).toInt()} ${3_000_000_000L.toInt()}")
    println("round: ${Math.round(2.4)} ${(2.5).toInt()} ${(-2.5).toInt()}")
    println("bigish: ${Long.MAX_VALUE / 3 * 3 == Long.MAX_VALUE - 1}")
}
