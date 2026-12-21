fun bitsOf(x: Int, width: Int = 8): String =
    (0 until width).reversed().map { if ((x shr it) and 1 == 1) '1' else '0' }.joinToString("")

fun reverseBits(x: Int): Int {
    var r = 0
    var v = x
    repeat(32) {
        r = (r shl 1) or (v and 1)
        v = v ushr 1
    }
    return r
}

fun isPowerOfTwo(x: Int): Boolean = x > 0 && (x and (x - 1)) == 0

fun lowestSetBit(x: Int): Int = x and -x

fun grayCode(n: Int): Int = n xor (n ushr 1)

fun singleNumber(xs: IntArray): Int {
    var acc = 0
    for (x in xs) acc = acc xor x
    return acc
}

fun parityOf(x: Long): Int = java.lang.Long.bitCount(x) and 1

fun subsets(items: List<String>): List<List<String>> {
    val out = ArrayList<List<String>>()
    for (mask in 0 until (1 shl items.size)) {
        val picked = items.indices.filter { mask and (1 shl it) != 0 }.map { items[it] }
        out.add(picked)
    }
    return out
}

fun packFlags(read: Boolean, write: Boolean, exec: Boolean, owner: Int): Int {
    var f = 0
    if (read) f = f or 0b100
    if (write) f = f or 0b010
    if (exec) f = f or 0b001
    return (owner shl 3) or f
}

fun main() {
    println(bitsOf(5))
    println(bitsOf(-1 and 0xFF))
    println(bitsOf(0b1011 shl 2, 10))
    println(reverseBits(1))
    println(reverseBits(0x0F))
    println(listOf(1, 2, 6, 12, 1024, 1023).map { isPowerOfTwo(it) })
    println(lowestSetBit(40))
    println((0..7).map { grayCode(it) })
    println(singleNumber(intArrayOf(4, 1, 2, 1, 2)))
    println(parityOf(7L) to parityOf(-1L))
    println(subsets(listOf("a", "b", "c")).filter { it.size == 2 })
    println(packFlags(read = true, write = false, exec = true, owner = 5))
    val f = packFlags(true, true, true, 3)
    println("owner=${f ushr 3} rw=${(f shr 1) and 3} exec=${f and 1}")
    println(Integer.toBinaryString(-8).length)
    println(Integer.toHexString(255 xor 0x0F))
    println(0x7FFFFFFF + 1 == Int.MIN_VALUE)
    println((-17) shr 2)
    println((-17) ushr 28)
    println(1L shl 40)
    println(1 shl 33)
    println(Long.MAX_VALUE.countOneBits() + Int.SIZE_BITS)
    println(Int.MAX_VALUE.inv())
    println(0b1101.countLeadingZeroBits() + 0b1101.countTrailingZeroBits())
    println(java.lang.Integer.reverse(1) == Int.MIN_VALUE)
    println(bitsOf(0xAB, 16))
    var mask = 0L
    for (i in listOf(3, 17, 40, 63)) mask = mask or (1L shl i)
    println(java.lang.Long.toBinaryString(mask).length to java.lang.Long.bitCount(mask))
}
