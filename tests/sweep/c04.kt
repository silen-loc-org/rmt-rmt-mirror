// Grid utilities: operator get/set with several indices, destructuring lambdas and repeat.
class Grid(val rows: Int, val cols: Int) {
    private val cells = IntArray(rows * cols)

    operator fun get(r: Int, c: Int): Int {
        check(r in 0 until rows && c in 0 until cols) { "out of grid: $r,$c" }
        return cells[r * cols + c]
    }

    operator fun set(r: Int, c: Int, value: Int) {
        cells[r * cols + c] = value
    }

    fun fill(f: (Int, Int) -> Int) {
        repeat(rows) { r ->
            repeat(cols) { c -> this[r, c] = f(r, c) }
        }
    }

    fun rowSums(): List<Int> = (0 until rows).map { r -> (0 until cols).sumOf { c -> this[r, c] } }

    fun transposed(): Grid {
        val g = Grid(cols, rows)
        for (r in 0 until rows) for (c in 0 until cols) g[c, r] = this[r, c]
        return g
    }

    override fun toString(): String = buildString {
        for (r in 0 until rows) {
            append((0 until cols).joinToString(" ") { c -> this@Grid[r, c].toString().padStart(3) })
            if (r < rows - 1) append('\n')
        }
    }
}

fun neighbours(g: Grid, r: Int, c: Int): List<Pair<Int, Int>> {
    val out = mutableListOf<Pair<Int, Int>>()
    for ((dr, dc) in listOf(-1 to 0, 1 to 0, 0 to -1, 0 to 1)) {
        val nr = r + dr
        val nc = c + dc
        if (nr in 0 until g.rows && nc in 0 until g.cols) out.add(nr to nc)
    }
    return out
}

fun main() {
    val g = Grid(3, 4)
    g.fill { r, c -> (r + 1) * (c + 2) }
    println(g)
    println("sums=${g.rowSums()}")

    val t = g.transposed()
    println("t[3,2]=${t[3, 2]} t.rows=${t.rows} t.cols=${t.cols}")

    g[1, 1] += 100
    g[2, 3] = g[2, 3] * -1
    println("g[1,1]=${g[1, 1]} g[2,3]=${g[2, 3]}")

    val ns = neighbours(g, 0, 0)
    println(ns)
    println(neighbours(g, 1, 2).map { (r, c) -> g[r, c] })

    var count = 0
    g.fill { r, c ->
        count++
        if ((r + c) % 2 == 0) r else c
    }
    println("filled=$count")
    println(g.rowSums())

    val labels = listOf("x", "y", "z")
    labels.forEachIndexed { i, s -> repeat(i + 1) { print(s) } }
    println()

    val pairs = listOf(10 to "ten", 20 to "twenty")
    for ((n, word) in pairs) println("$word=$n")
    val mapped = pairs.map { (n, w) -> "${w.uppercase()}:${n / 3}" }
    println(mapped)
    println(pairs.associate { (n, w) -> w to n * 2 })

    try {
        println(g[5, 5])
    } catch (e: IllegalStateException) {
        println("caught ${e.message}")
    }

    val diag = (0 until minOf(g.rows, g.cols)).map { g[it, it] }
    println("diag=$diag")
    println(diag.reduce { a, b -> a * 2 - b })
}
