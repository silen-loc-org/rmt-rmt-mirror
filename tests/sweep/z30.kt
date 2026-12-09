// Byte and Short: ++ and overflow on Byte, Short + Short widening to Int, toByte/toShort wrap, ByteArray with
// unsigned masks, Short ushr, Byte times Int, and a checksum that accumulates into a Byte.
fun checksum(bs: ByteArray): Int {
    var s: Byte = 0
    for (b in bs) s = (s + b).toByte()
    return s.toInt()
}

fun main() {
    var b: Byte = 120
    b++
    println(b)
    b = (b + 10).toByte()
    println(b)
    val s: Short = 32767
    println(s + 1)
    println((s + 1).toShort())
    println(s.toInt() * 2)
    val bytes = byteArrayOf(100, 100, 100, -128)
    println(checksum(bytes))
    println(bytes.map { it.toInt() and 0xFF })
    println(bytes[3].toUByte())
    println(bytes.sumOf { it.toInt() })
    val sh: Short = -2
    println(sh.toInt() ushr 28)
    println(sh.toUShort())
    println((-1).toByte().toInt() and 0xff)
    val mixed: Byte = 3
    println(mixed * 50)
    println(mixed.toLong() * 1_000_000_000_000L)
    println(b.compareTo(s.toByte()))
    println(Byte.MAX_VALUE + 1)
    println(Short.MIN_VALUE.toInt() - 1)
    val tiny: Byte = (s / 1000).toByte()
    println(tiny * tiny)
}
