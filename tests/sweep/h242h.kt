typealias Grid = Array<Array<Int>>

fun makeGrid(n: Int, f: (Int, Int) -> Int): Grid = Array(n) { r -> Array(n) { c -> f(r, c) } }

fun spiral(g: Grid): List<Int> {
    val out = mutableListOf<Int>()
    var top = 0
    var bottom = g.size - 1
    var left = 0
    var right = g[0].size - 1
    while (top <= bottom && left <= right) {
        for (c in left..right) out += g[top][c]
        top++
        for (r in top..bottom) out += g[r][right]
        right--
        if (top <= bottom) {
            for (c in right downTo left) out += g[bottom][c]
            bottom--
        }
        if (left <= right) {
            for (r in bottom downTo top) out += g[r][left]
            left++
        }
    }
    return out
}

fun transpose(g: Grid): Grid = Array(g[0].size) { c -> Array(g.size) { r -> g[r][c] } }

fun lifeStep(g: Grid): Grid {
    val n = g.size
    return Array(n) { r ->
        Array(n) { c ->
            var live = 0
            for (dr in -1..1) for (dc in -1..1) {
                if (dr == 0 && dc == 0) continue
                val rr = r + dr
                val cc = c + dc
                if (rr in 0 until n && cc in 0 until n) live += g[rr][cc]
            }
            if (live == 3 || (live == 2 && g[r][c] == 1)) 1 else 0
        }
    }
}

fun Grid.show(): String = joinToString("\n") { row ->
    row.joinToString(" ") { if (it == 1) "#" else "." }
}

fun rowSums(g: Grid): Array<Int> = Array(g.size) { r -> g[r].sum() }

fun main() {
    val g = makeGrid(4) { r, c -> r * 4 + c + 1 }
    println(spiral(g))
    println(rowSums(g).toList())
    println(transpose(g)[0].toList())
    println(g[2][3] + g[3][0] * 2)

    val blinker = makeGrid(5) { r, c -> if (c == 2 && r in 1..3) 1 else 0 }
    println(blinker.show())
    println()
    val next = lifeStep(blinker)
    println(next.show())
    println()
    println(lifeStep(next).show() == blinker.show())

    val tri = Array(5) { r -> Array(r + 1) { c -> if (c == 0 || c == r) 1 else 0 } }
    for (r in 2 until tri.size) {
        for (c in 1 until r) tri[r][c] = tri[r - 1][c - 1] + tri[r - 1][c]
    }
    println(tri.joinToString(" | ") { row -> row.joinToString(",") })

    val jagged: Array<Array<Int>> = arrayOf(arrayOf(1), arrayOf(2, 3), arrayOf())
    println(jagged.sumOf { it.size } to jagged.map { it.sum() })
}
