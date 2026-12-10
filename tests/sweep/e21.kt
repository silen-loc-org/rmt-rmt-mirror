// Conway's life on a small torus: a Grid class with get/set operators over Int pairs, labelled nested
// loops that count neighbours, a generation history as a List, and rendering to a StringBuilder.
class Grid(val h: Int, val w: Int, cells: List<String>) {
    private val live = BooleanArray(h * w)

    init {
        require(cells.size == h && cells.all { it.length == w }) { "shape mismatch" }
        for (r in 0 until h) for (c in 0 until w) live[r * w + c] = cells[r][c] == '#'
    }

    operator fun get(r: Int, c: Int): Boolean = live[((r % h) + h) % h * w + ((c % w) + w) % w]

    operator fun set(r: Int, c: Int, v: Boolean) {
        live[r * w + c] = v
    }

    fun neighbours(r: Int, c: Int): Int {
        var n = 0
        outer@ for (dr in -1..1) {
            for (dc in -1..1) {
                if (dr == 0 && dc == 0) continue
                if (dr == 2) break@outer
                if (this[r + dr, c + dc]) n++
            }
        }
        return n
    }

    fun step(): Grid {
        val lines = (0 until h).map { r ->
            buildString {
                for (c in 0 until w) {
                    val n = neighbours(r, c)
                    val alive = this@Grid[r, c]
                    append(
                        when {
                            alive && (n == 2 || n == 3) -> '#'
                            !alive && n == 3 -> '#'
                            else -> '.'
                        },
                    )
                }
            }
        }
        return Grid(h, w, lines)
    }

    fun population(): Int = live.count { it }

    fun render(): String {
        val sb = StringBuilder()
        for (r in 0 until h) {
            for (c in 0 until w) sb.append(if (this[r, c]) '#' else '.')
            if (r < h - 1) sb.append('/')
        }
        return sb.toString()
    }
}

fun main() {
    var g = Grid(5, 5, listOf(
        ".....",
        "..#..",
        "..#..",
        "..#..",
        ".....",
    ))
    val history = mutableListOf<String>()
    for (gen in 0 until 4) {
        history.add(g.render())
        println("gen $gen pop=${g.population()} n(2,2)=${g.neighbours(2, 2)}")
        g = g.step()
    }
    history.forEach { println(it) }
    val glider = Grid(4, 4, listOf(".#..", "..#.", "###.", "....")).also { it[3, 3] = true }
    println(glider.render())
    println(glider.step().render())
    println(glider.neighbours(0, 0) + glider.neighbours(3, 3))
    println(glider[-1, -1] to glider[4, 4])
    try {
        Grid(2, 2, listOf("..", "."))
    } catch (e: IllegalArgumentException) {
        println(e.message)
    }
    val labels = listOf("row0", "row1").withIndex().joinToString { "${it.index}=${it.value}" }
    println(labels)
}
