// Packet framing: ByteArray and UByte-free byte work, a value class header, and bit-packed fields with Int and Long.
@JvmInline
value class Header(val raw: Int) {
    val version: Int get() = raw ushr 28
    val length: Int get() = raw and 0xFFFF
    val flags: Int get() = (raw ushr 16) and 0x0FFF

    fun withLength(n: Int): Header {
        require(n in 0..0xFFFF) { "length too big: $n" }
        return Header((raw and 0xFFFF.inv()) or n)
    }
}

class Packet(val header: Header, val payload: ByteArray) {
    fun checksum(): Int {
        var sum = 0
        for (b in payload) sum = (sum + (b.toInt() and 0xFF)) and 0xFFFF
        return sum
    }

    override fun toString(): String =
        "Packet(v${header.version}, len=${header.length}, flags=${header.flags.toString(2)}, sum=${checksum()})"
}

fun encode(p: Packet): ByteArray {
    val out = ByteArray(4 + p.payload.size)
    val h = p.header.raw
    out[0] = (h ushr 24).toByte()
    out[1] = (h ushr 16).toByte()
    out[2] = (h ushr 8).toByte()
    out[3] = h.toByte()
    System.arraycopy(p.payload, 0, out, 4, p.payload.size)
    return out
}

fun decode(bytes: ByteArray): Packet? {
    if (bytes.size < 4) return null
    val h = ((bytes[0].toInt() and 0xFF) shl 24) or
        ((bytes[1].toInt() and 0xFF) shl 16) or
        ((bytes[2].toInt() and 0xFF) shl 8) or
        (bytes[3].toInt() and 0xFF)
    val header = Header(h)
    val body = bytes.copyOfRange(4, bytes.size)
    return if (header.length == body.size) Packet(header, body) else null
}

fun main() {
    val payload = "hello".toByteArray()
    val h = Header(0x2000_0000).withLength(payload.size).let { Header(it.raw or (0b101 shl 16)) }
    println("version=${h.version} length=${h.length} flags=${h.flags}")
    val pkt = Packet(h, payload)
    println(pkt)

    val wire = encode(pkt)
    println(wire.size)
    println(wire.take(4).map { it.toInt() and 0xFF })
    val back = decode(wire)
    println(back)
    println(back?.payload?.decodeToString())

    println(decode(byteArrayOf(1, 2)))
    println(decode(wire.copyOf(wire.size - 1)))
    println(runCatching { h.withLength(70000) }.exceptionOrNull()?.message)

    val bytes = byteArrayOf(-1, 127, -128, 0)
    println(bytes.map { it.toInt() })
    println(bytes.sum())
    println(bytes.toList().map { it.toInt() and 0xFF })
    println(Packet(Header(0), ByteArray(0)))
    println(bytes.contentEquals(byteArrayOf(-1, 127, -128, 0)))
    val fill = ByteArray(3) { (it * 40).toByte() }
    println(fill.joinToString(prefix = "[", postfix = "]") { it.toString() })
    println(String(payload.reversedArray()))
    println(Long.SIZE_BITS + Int.SIZE_BYTES)
    println(0xAB.toByte().toInt())
    println(Integer.toHexString(h.raw))
}
