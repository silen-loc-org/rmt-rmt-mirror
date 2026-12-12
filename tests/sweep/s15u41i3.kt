// Row 15u41i3: an inline call inside a && / || argument of require/check (the temps of all
// must start at the call entry slot). Mirrors sweep e21 (Grid constructor).
class Grid(val h: Int, val w: Int, cells: List<String>) {
    private val live = BooleanArray(h * w)

    init {
        require(cells.size == h && cells.all { it.length == w }) { "shape mismatch" }
        for (r in 0 until h) for (c in 0 until w) live[r * w + c] = cells[r][c] == '#'
    }

    fun count(): Int = live.count { it }
}

fun check(h: Int, w: Int, cells: List<String>): Int {
    check(cells.size == h || cells.any { it.length == w }) { "m" }
    var n = 0
    for (r in 0 until h) n += r
    return n
}

fun main() {
    println(Grid(2, 2, listOf("#.", ".#")).count())
    println(check(2, 2, listOf("ab", "cd")))
    try {
        Grid(2, 2, listOf("..", "."))
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
}
