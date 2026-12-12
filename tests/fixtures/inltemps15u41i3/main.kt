class Grid(val h: Int, val w: Int, cells: List<String>) {
    private val live = BooleanArray(h * w)

    init {
        require(cells.size == h && cells.all { it.length == w }) { "shape mismatch" }
        for (r in 0 until h) live[r * w] = true
    }
}

fun check(h: Int, w: Int, cells: List<String>) {
    require(cells.size == h && cells.all { it.length == w }) { "m" }
    for (r in 0 until h) println(r)
}

fun orCheck(h: Int, w: Int, cells: List<String>) {
    require(cells.size == h || cells.any { it.length == w }) { "m" }
    for (r in 0 until h) println(r)
}

fun main() {
    val g = Grid(1, 2, listOf("ab"))
    check(1, 2, listOf("ab"))
    orCheck(1, 2, listOf("ab"))
    println(g.h)
}
