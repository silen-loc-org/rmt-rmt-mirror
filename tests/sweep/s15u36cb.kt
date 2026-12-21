fun hash32(s: String): UInt {
    var h = 2166136261u
    for (ch in s) {
        h = h xor ch.code.toUInt()
    }
    return h
}

fun a2(u: UInt, c: Char): UInt {
    val h = u xor c.code.toUInt()
    return h
}

fun main() {
    println(hash32("kotlin"))
    println(hash32(""))
    println(a2(3u, 'c'))
    val u: UInt = 4_000_000_000u
    val v: UInt = 7u
    println(u xor v)
    println(u and v)
    println(u or v)
    println(u.inv())
    println(u shl 3)
    println(u shr 3)
    println(u < v)
    println(u.compareTo(v))
    println(u.toULong())
    println(u.toUByte())
    println(u.toUShort())
    println(u.toUInt())
    val w: ULong = 9uL
    println(w xor 3uL)
    println(w.inv())
    println(w.toUInt())
    println(w.toUByte())
    println(w.toUShort())
    val b: UByte = 250u
    val c: UByte = 3u
    println(b xor c)
    println(b.inv())
    println(b.toUByte())
    val s: UShort = 500u
    println(s.inv())
    println(s.toUShort())
    println(s and s)
}
