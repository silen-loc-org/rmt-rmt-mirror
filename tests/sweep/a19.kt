// Bit manipulation and checksums: shifts, xor, masks, and a small hash function.
const val MASK = 0xFFFF_FFFFL
const val PRIME = 16777619L

fun fnv1a(s: String): Long {
    var h = 2166136261L
    for (ch in s) {
        h = h xor ch.code.toLong()
        h = (h * PRIME) and MASK
    }
    return h
}

fun popcount(x: Long): Int {
    var n = x
    var c = 0
    while (n != 0L) {
        n = n and (n - 1)
        c++
    }
    return c
}

fun rotl(x: Int, r: Int): Int = (x shl r) or (x ushr (32 - r))

fun toBinary(v: Int, width: Int): String {
    val sb = StringBuilder()
    for (i in width - 1 downTo 0) sb.append(if (((v shr i) and 1) == 1) '1' else '0')
    return sb.toString()
}

fun adler(data: ByteArray): Int {
    var a = 1
    var b = 0
    for (x in data) {
        a = (a + (x.toInt() and 0xFF)) % 65521
        b = (b + a) % 65521
    }
    return (b shl 16) or a
}

fun main() {
    println(fnv1a(""))
    println(fnv1a("a"))
    println(fnv1a("kotlin"))
    println(popcount(255L))
    println(popcount(-1L))
    println(rotl(0x80000001.toInt(), 1))
    println(toBinary(37, 8))
    println(toBinary(-2, 4))
    println(0xF0 xor 0x3C)
    println(1 shl 31)
    println(1L shl 40)
    println(-16 shr 2)
    println(-16 ushr 28)
    println(-16L ushr 60)
    println(0b1011.inv())
    println(adler("Wikipedia".toByteArray()))
    println(Long.MIN_VALUE.toString(16))
    println(255.toString(2).length)
    println(MASK.toString(16))
    println("%08x".format(fnv1a("hi").toInt()))
    val bits = (0 until 8).map { (0xA5 shr it) and 1 }
    println(bits)
}
