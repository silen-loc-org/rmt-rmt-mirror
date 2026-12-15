// Row 15u46 shape: an inline `require` whose argument is a Long range test with a Long temporary,
// followed by locals. kotlinc stores the temporary in slot 4, rmt in slot 6 (bytes differ, runs identically).
object Packed15u46 {
    const val ID_MASK = (1L shl 24) - 1
    const val KIND_MASK = (1L shl 8) - 1
    const val SCORE_MASK = (1L shl 16) - 1

    fun pack(id: Int, kind: Int, score: Int): Long {
        require(id.toLong() in 0..ID_MASK) { "id out of range: $id" }
        val k = kind.toLong() and KIND_MASK
        val s = score.toLong() and SCORE_MASK
        return (id.toLong() shl 24) or (k shl 16) or s
    }
}

fun main() {
    println(Packed15u46.pack(1, 2, 3))
    println(Packed15u46.pack(16777215, 255, 65535))
    println(runCatching { Packed15u46.pack(16777216, 0, 0) }.exceptionOrNull()?.message)
}
