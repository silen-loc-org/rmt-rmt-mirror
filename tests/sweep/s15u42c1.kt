class Grid(val rows: List<IntArray>, val tags: List<String>) {
    fun sameShape(other: Any?): Boolean = other is Grid && rows.size == other.rows.size &&
        rows.indices.all { rows[it].contentEquals(other.rows[it]) }

    fun allTagged(): Boolean = tags.isNotEmpty() &&
        tags.indices.all { tags[it].isNotEmpty() }

    fun sameTags(other: Grid): Boolean = tags.size == other.tags.size ||
        tags.indices.any { tags[it] == other.tags.getOrNull(it) }
}

fun main() {
    val a = Grid(listOf(intArrayOf(1, 2), intArrayOf(3)), listOf("x", "y"))
    val b = Grid(listOf(intArrayOf(9, 8), intArrayOf(7)), listOf("x", "z"))
    val c = Grid(listOf(intArrayOf(1)), listOf("q"))
    println(a.sameShape(b))
    println(a.sameShape(c))
    println(a.sameShape("nope"))
    println(a.allTagged())
    println(Grid(emptyList(), emptyList()).allTagged())
    println(a.sameTags(c))
    println(c.sameTags(c))
}
