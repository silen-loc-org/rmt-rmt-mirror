fun hash32(s: String): UInt {
    var h = 2166136261u
    for (ch in s) {
        h = h xor ch.code.toUInt()
        h *= 16777619u
    }
    return h
}

fun checksum(bytes: ByteArray): ULong {
    var acc = 0uL
    for (b in bytes) acc = acc * 31uL + (b.toInt() and 0xff).toULong()
    return acc
}

fun parseHex(s: String): Long {
    var v = 0L
    for (c in s) {
        if (c == '_') continue
        v = v * 16 + c.digitToInt(16)
    }
    return v
}

fun mix(x: Long): Long {
    var z = x + -7046029254386353131L
    z = (z xor (z ushr 30)) * -4658895280553007687L
    z = (z xor (z ushr 27)) * -7723592293110705685L
    return z xor (z ushr 31)
}

fun caesar(s: String, k: Int): String = buildString {
    for (ch in s) {
        when (ch) {
            in 'a'..'z' -> append('a' + (ch - 'a' + k).mod(26))
            in 'A'..'Z' -> append('A' + (ch - 'A' + k).mod(26))
            else -> append(ch)
        }
    }
}

fun digitsSum(n: Long): Int {
    var x = if (n < 0) -n else n
    var s = 0
    while (x > 0) {
        s += (x % 10).toInt()
        x /= 10
    }
    return s
}

fun main() {
    println(hash32("kotlin"))
    println(hash32("") to hash32("a"))
    println(checksum("rmt-port".toByteArray()))
    println(checksum(byteArrayOf(-1, -1, -1, -1, -1, -1, -1, -1, -1, -1)))

    println(parseHex("ff_ff"))
    println(parseHex("7fff_ffff_ffff_ffff"))
    println(mix(1L).toString(16))
    println(mix(-1L).toString(16).padStart(16, '0'))

    val a: UInt = 4_000_000_000u
    val b: UInt = 500_000_000u
    println(a + b)
    println(b - a)
    println(a / 7u to a % 7u)
    println(a.toLong() * 2)
    println(UByte.MAX_VALUE + 1u)
    val small: UByte = 250u
    println((small + 10u).toUByte())
    println(listOf(1u, 2u, 3u).sum())
    println(ULong.MAX_VALUE / 3uL)
    println(uintArrayOf(7u, 9u).sum())

    val big = Long.MAX_VALUE
    var wrapped = big
    wrapped += 1
    println(wrapped)
    println(Int.MAX_VALUE + 1)
    println(Int.MIN_VALUE - 1)
    val zero = 0L
    println(big / (zero - 2) + 1)
    println(Long.MIN_VALUE.toString(2).length)
    println((-17) % 5 to (-17).mod(5))
    println((-7 / 2) to ((-7 shr 1) to (-7 ushr 28)))

    println('a'.code + 1)
    println(Char(66))
    println(65.toChar())
    println('z' - 'a')
    println('7'.digitToInt() * '3'.digitToInt())
    println('f'.digitToInt(16) + 'A'.code)
    println(caesar("Hello, World!", 3))
    println(caesar(caesar("abcxyz", 5), -5))
    println('x'.isLetter() && '4'.isDigit() && !' '.isLetterOrDigit())
    println(255.toString(2).length + 255.toString(16).length)
    println(digitsSum(-98765L) + digitsSum(Long.MAX_VALUE))
    println(0x7fff_ffff + 0b101 + 0x17)
}
