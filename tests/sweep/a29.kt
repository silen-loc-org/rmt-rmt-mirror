// Conway's game of life on a small grid: neighbour counting, generations, and a text renderer.
class Life(private val w: Int, private val h: Int, seed: List<String>) {
    private var cells: Array<BooleanArray> = Array(h) { r ->
        BooleanArray(w) { c -> seed.getOrNull(r)?.getOrNull(c) == '#' }
    }

    private fun neighbours(r: Int, c: Int): Int {
        var n = 0
        for (dr in -1..1) for (dc in -1..1) {
            if (dr == 0 && dc == 0) continue
            val rr = (r + dr + h) % h
            val cc = (c + dc + w) % w
            if (cells[rr][cc]) n++
        }
        return n
    }

    fun step(): Int {
        val next = Array(h) { BooleanArray(w) }
        var changed = 0
        for (r in 0 until h) for (c in 0 until w) {
            val n = neighbours(r, c)
            val alive = cells[r][c]
            next[r][c] = when {
                alive && (n == 2 || n == 3) -> true
                !alive && n == 3 -> true
                else -> false
            }
            if (next[r][c] != alive) changed++
        }
        cells = next
        return changed
    }

    fun population(): Int = cells.sumOf { row -> row.count { it } }

    fun render(): String = buildString {
        for (row in cells) {
            for (cell in row) append(if (cell) '#' else '.')
            append('\n')
        }
    }
}

fun main() {
    val life = Life(
        6, 5, listOf(
            "......",
            "..#...",
            "...#..",
            ".###..",
            "......",
        )
    )
    print(life.render())
    println("pop=${life.population()}")
    for (gen in 1..3) {
        val changed = life.step()
        println("gen $gen changed=$changed pop=${life.population()}")
    }
    print(life.render())
    val blinker = Life(5, 5, listOf(".....", "..#..", "..#..", "..#..", "....."))
    blinker.step()
    print(blinker.render())
    println(blinker.population())
}
