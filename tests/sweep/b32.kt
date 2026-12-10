// Bit-packed records in a Long: encode and decode fields with shifts and masks, and a packed table.
object Packed {
    const val ID_BITS = 24
    const val KIND_BITS = 8
    const val SCORE_BITS = 16
    const val ID_MASK = (1L shl ID_BITS) - 1
    const val KIND_MASK = (1L shl KIND_BITS) - 1
    const val SCORE_MASK = (1L shl SCORE_BITS) - 1

    fun pack(id: Int, kind: Int, score: Int): Long {
        require(id.toLong() in 0..ID_MASK) { "id out of range: $id" }
        val k = kind.toLong() and KIND_MASK
        val s = score.toLong() and SCORE_MASK
        return (id.toLong() shl (KIND_BITS + SCORE_BITS)) or (k shl SCORE_BITS) or s
    }

    fun id(p: Long): Int = ((p ushr (KIND_BITS + SCORE_BITS)) and ID_MASK).toInt()

    fun kind(p: Long): Int = ((p ushr SCORE_BITS) and KIND_MASK).toInt()

    fun score(p: Long): Int = (p and SCORE_MASK).toInt()
}

data class Unpacked(val id: Int, val kind: Int, val score: Int)

fun Long.unpack(): Unpacked = Unpacked(Packed.id(this), Packed.kind(this), Packed.score(this))

fun checksum(words: LongArray): Long {
    var acc = 0L
    for (w in words) {
        acc = acc xor w
        acc = (acc shl 7) or (acc ushr 57)
    }
    return acc
}

fun bestScore(words: List<Long>, kind: Int): Int? =
    words.filter { Packed.kind(it) == kind }.maxOfOrNull { Packed.score(it) }

fun main() {
    val rows = listOf(
        Triple(1, 3, 500),
        Triple(70000, 255, 65535),
        Triple(42, 7, 0),
        Triple(16777215, 1, 9)
    )
    val packed = rows.map { (id, kind, score) -> Packed.pack(id, kind, score) }
    for (p in packed) {
        println(p.unpack())
    }
    println(packed.map { java.lang.Long.toHexString(it) })

    println(Packed.pack(5, 300, 70000).unpack())
    println(runCatching { Packed.pack(-1, 0, 0) }.isFailure)
    println(runCatching { Packed.pack(16777216, 0, 0) }.exceptionOrNull()?.message)

    val arr = LongArray(packed.size) { packed[it] }
    println(checksum(arr))
    println(bestScore(packed, 3))
    println(bestScore(packed, 99))

    val sorted = packed.sortedBy { Packed.score(it) }.map { Packed.id(it) }
    println(sorted)
    println(Packed.ID_MASK)
    println(Packed.KIND_MASK + Packed.SCORE_MASK)
    println((packed[1] and Packed.SCORE_MASK) == 65535L)
    println(java.lang.Long.bitCount(packed[0]))
    println(packed.sumOf { Packed.kind(it) })
}
