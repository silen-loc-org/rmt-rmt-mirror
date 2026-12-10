// Bit set and flag enum: bit operations on Int and Long, an enum with constructor properties, and a value class of flags.
enum class Perm(val bit: Int) {
    READ(1 shl 0),
    WRITE(1 shl 1),
    EXEC(1 shl 2),
    ADMIN(1 shl 3);

    companion object {
        fun fromMask(mask: Int): Set<Perm> = entries.filter { mask and it.bit != 0 }.toSet()
    }
}

@JvmInline
value class Flags(val bits: Int) {
    fun has(p: Perm): Boolean = bits and p.bit == p.bit
    fun with(p: Perm): Flags = Flags(bits or p.bit)
    fun without(p: Perm): Flags = Flags(bits and p.bit.inv())
    fun count(): Int = Integer.bitCount(bits)
}

class BitSetLike(private val words: LongArray) {
    constructor(size: Int) : this(LongArray((size + 63) / 64))

    fun set(i: Int) {
        words[i ushr 6] = words[i ushr 6] or (1L shl (i and 63))
    }

    fun get(i: Int): Boolean = (words[i ushr 6] ushr (i and 63)) and 1L == 1L

    fun cardinality(): Int = words.sumOf { java.lang.Long.bitCount(it) }

    fun toIndices(): List<Int> {
        val out = ArrayList<Int>()
        for (i in 0 until words.size * 64) if (get(i)) out.add(i)
        return out
    }
}

fun grayCode(n: Int): List<Int> = (0 until (1 shl n)).map { it xor (it shr 1) }

fun reverseBits8(x: Int): Int {
    var v = x and 0xFF
    var r = 0
    repeat(8) {
        r = (r shl 1) or (v and 1)
        v = v ushr 1
    }
    return r
}

fun main() {
    val f = Flags(0).with(Perm.READ).with(Perm.EXEC)
    println("bits=${f.bits} count=${f.count()}")
    println(Perm.values().map { f.has(it) })
    val g = f.without(Perm.READ).with(Perm.ADMIN)
    println("g=${g.bits} read=${g.has(Perm.READ)} admin=${g.has(Perm.ADMIN)}")
    println(Perm.fromMask(11))
    println(Perm.fromMask(0).isEmpty())
    println(Perm.valueOf("WRITE").bit)

    val bs = BitSetLike(130)
    for (i in listOf(0, 5, 63, 64, 129)) bs.set(i)
    println(bs.toIndices())
    println(bs.cardinality())
    println(bs.get(64) to bs.get(65))

    println(grayCode(3))
    println(grayCode(2).map { it.toString(2).padStart(2, '0') })
    println(reverseBits8(1))
    println(reverseBits8(0b1011_0000))

    println(Integer.toBinaryString(42))
    println(Integer.toHexString(-1))
    println(java.lang.Long.toHexString(255L shl 32))
    println(java.lang.Long.numberOfTrailingZeros(64L))
    println(Integer.highestOneBit(100))
    println(Integer.reverse(1) ushr 31)
    println(-8 shr 1)
    println(-8 ushr 28)
    println(5 and 3 or 8 xor 2)
    println((1 shl 31) - 1 + (1 shl 31) == -1)
    println(0x7FFF_FFFFL + 1L)
    println(Long.MIN_VALUE.inv())
    println(65.toChar().code + 'a'.code.inv().and(0xF))
    println(Integer.parseInt("-7f", 16))
    println(java.lang.Long.parseLong("1010", 2))
}
