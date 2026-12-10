// Bit operations: masks, shifts, bitCount, flags as Int and Long, and a small bitset class.
const val READ = 1 shl 0
const val WRITE = 1 shl 1
const val EXEC = 1 shl 2
const val HIDDEN = 1 shl 7

fun perms(flags: Int): String {
    val sb = StringBuilder()
    sb.append(if (flags and READ != 0) 'r' else '-')
    sb.append(if (flags and WRITE != 0) 'w' else '-')
    sb.append(if (flags and EXEC != 0) 'x' else '-')
    if (flags and HIDDEN != 0) sb.append('h')
    return sb.toString()
}

class BitSet64 {
    private var bits: Long = 0L

    fun set(i: Int): BitSet64 {
        bits = bits or (1L shl i)
        return this
    }

    fun clear(i: Int): BitSet64 {
        bits = bits and (1L shl i).inv()
        return this
    }

    fun get(i: Int): Boolean = (bits ushr i) and 1L == 1L

    fun count(): Int = java.lang.Long.bitCount(bits)

    fun lowest(): Int = if (bits == 0L) -1 else java.lang.Long.numberOfTrailingZeros(bits)

    fun toBinary(width: Int): String =
        (width - 1 downTo 0).map { if (get(it)) '1' else '0' }.joinToString("")
}

fun grayCode(n: Int): Int = n xor (n ushr 1)

fun reverseBits8(x: Int): Int {
    var r = 0
    var v = x and 0xFF
    repeat(8) {
        r = (r shl 1) or (v and 1)
        v = v ushr 1
    }
    return r
}

fun isPowerOfTwo(n: Long): Boolean = n > 0 && (n and (n - 1)) == 0L

fun main() {
    println(perms(READ or EXEC))
    println(perms(READ or WRITE or HIDDEN))
    println(perms(0))
    val toggled = (READ or WRITE) xor WRITE
    println(toggled == READ)
    println(Integer.toBinaryString(HIDDEN or EXEC))

    val bs = BitSet64().set(0).set(3).set(63)
    println(bs.count())
    println(bs.get(3) to bs.get(4))
    println(bs.clear(3).count())
    println(bs.lowest())
    println(bs.toBinary(8))
    println(BitSet64().lowest())

    println((0..7).map { grayCode(it) })
    println(reverseBits8(1))
    println(reverseBits8(0b1011_0000))
    println(isPowerOfTwo(1024L))
    println(isPowerOfTwo(1000L))

    val x = -17
    println(x shr 2)
    println(x ushr 28)
    println(x and 0xF)
    println(x.inv())
    println(1 shl 31)
    println(1L shl 40)
    println((1 shl 33))
    println(0xFFL.toInt().toByte())
    println(java.lang.Integer.rotateLeft(0x80000001.toInt(), 1))
    println(Long.SIZE_BITS.toLong() * java.lang.Long.bitCount(-1L))

    var mask = 0
    for (i in listOf(1, 4, 6)) mask = mask or (1 shl i)
    println(Integer.toHexString(mask))
}
