data class Matrix(val rows: List<IntArray>) {
    override fun equals(other: Any?): Boolean = other is Matrix && rows.size == other.rows.size &&
        rows.indices.all { rows[it].contentEquals(other.rows[it]) }
}

fun main() {
    println(Matrix(listOf(intArrayOf(1))) == Matrix(listOf(intArrayOf(1))))
}
