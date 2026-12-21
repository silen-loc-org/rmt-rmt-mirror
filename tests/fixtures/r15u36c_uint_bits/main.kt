fun f1(u: UInt, v: UInt): UInt = u xor v
fun f2(u: UInt, v: UInt): UInt = u and v
fun f3(u: UInt, v: UInt): UInt = u or v
fun f4(u: UInt): UInt = u.inv()
fun f5(u: UInt): UInt = u shl 3
fun f6(u: UInt): UInt = u shr 3
fun f7(u: UInt, v: UInt): UInt = u % v
fun f8(u: UInt, v: UInt): Boolean = u < v
fun f9(u: UInt, v: UInt): Int = u.compareTo(v)
fun g1(u: UInt): Int = u.toInt()
fun g2(u: UInt): Long = u.toLong()
fun g3(u: UInt): ULong = u.toULong()
fun g4(u: UInt): UByte = u.toUByte()
fun g5(u: UInt): UShort = u.toUShort()
fun g6(u: UInt): String = u.toString()
fun g7(u: UInt): UInt = u.toUInt()
fun h1(u: ULong, v: ULong): ULong = u xor v
fun h2(u: ULong, v: ULong): ULong = u and v
fun h3(u: ULong): ULong = u.inv()
fun h4(u: ULong): ULong = u shl 3
fun h5(u: ULong): ULong = u shr 3
fun h6(u: ULong, v: ULong): ULong = u % v
fun h7(u: ULong, v: ULong): Boolean = u < v
fun h8(u: ULong): Int = u.toInt()
fun h9(u: ULong): UInt = u.toUInt()
fun i1(u: UInt, v: UInt): Boolean = u == v
fun i2(u: ULong, v: ULong): Int = u.compareTo(v)

fun k1(u: ULong): UByte = u.toUByte()
fun k2(u: ULong): UShort = u.toUShort()
fun k3(u: ULong): ULong = u.toULong()
fun k4(u: UInt): UInt = u.toUInt()
fun k5(u: UByte, v: UByte): UByte = u xor v
fun k6(u: UByte, v: UByte): UByte = u and v
fun k7(u: UByte): UByte = u.inv()
fun k8(u: UByte, v: UByte): UByte = u or v
fun k9(u: UByte): UByte = u.toUByte()
fun m6(u: UShort): UShort = u.toUShort()
fun m7(u: UShort, v: UShort): UShort = u xor v
fun m8(u: UShort): UShort = u.inv()
fun m9(u: UShort, v: UShort): UShort = u and v
fun n1(u: ULong): UInt = u.toUInt()

fun a4(u: UInt, v: UInt): UInt {
    var h = u
    h = h xor v
    return h
}

fun main() {
    val u: UInt = 4_000_000_000u
    val v: UInt = 7u
    println(u xor v)
    println(u and v)
    println(u or v)
    println(u.inv())
    println(u shl 3)
    println(u shr 3)
    println(u % v)
    println(u < v)
    println(u.compareTo(v))
    println(u.toInt())
    println(u.toLong())
    println(u.toULong())
    println(u.toUByte())
    println(u.toUShort())
    println(u.toString())
    println(u.toUInt())
    val w: ULong = 9uL
    println(w xor 3uL)
    println(w and 3uL)
    println(w.inv())
    println(w shl 3)
    println(w shr 3)
    println(w % 4uL)
    println(w < 3uL)
    println(w.toInt())
    println(w.toUInt())
    val b: UByte = 250u
    val c: UByte = 3u
    println(b xor c)
    println(b.toUByte())
    val s: UShort = 500u
    println(s.inv())
    println(s.toUShort())
    println(w.toUInt())
    println(s xor s)
    println(a4(5u, 6u))
}
