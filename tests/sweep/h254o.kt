class Grid(val rows: Int, val cols: Int, private val cells: CharArray) {
    fun at(r: Int, c: Int): Char = cells[r * cols + c]

    fun inside(r: Int, c: Int) = r in 0 until rows && c in 0 until cols

    fun find(ch: Char): Pair<Int, Int>? {
        for (i in cells.indices) if (cells[i] == ch) return i / cols to i % cols
        return null
    }

    fun render(): String = (0 until rows).joinToString("\n") { r ->
        String(cells, r * cols, cols)
    }

    companion object {
        fun parse(lines: List<String>): Grid {
            val rows = lines.size
            val cols = lines.maxOf { it.length }
            val arr = CharArray(rows * cols) { '#' }
            for ((r, line) in lines.withIndex()) {
                for ((c, ch) in line.withIndex()) arr[r * cols + c] = ch
            }
            return Grid(rows, cols, arr)
        }
    }
}

val DIRS: Array<Pair<Int, Int>> = arrayOf(0 to 1, 1 to 0, 0 to -1, -1 to 0)

fun bfs(g: Grid, start: Pair<Int, Int>, goal: Char): Pair<IntArray, Int> {
    val dist = IntArray(g.rows * g.cols) { -1 }
    val q = ArrayDeque<Int>()
    val s = start.first * g.cols + start.second
    dist[s] = 0
    q.addLast(s)
    var reached = -1
    search@ while (q.isNotEmpty()) {
        val cur = q.removeFirst()
        val r = cur / g.cols
        val c = cur % g.cols
        if (g.at(r, c) == goal) {
            reached = cur
            break@search
        }
        for ((dr, dc) in DIRS) {
            val nr = r + dr
            val nc = c + dc
            if (!g.inside(nr, nc) || g.at(nr, nc) == '#') continue
            val ni = nr * g.cols + nc
            if (dist[ni] >= 0) continue
            dist[ni] = dist[cur] + 1
            q.addLast(ni)
        }
    }
    return dist to reached
}

fun countReachable(dist: IntArray): Int = dist.count { it >= 0 }

fun longestPath(dist: IntArray): Int {
    var best = 0
    for (d in dist) if (d > best) best = d
    return best
}

fun floodRegions(g: Grid): List<Int> {
    val seen = BooleanArray(g.rows * g.cols)
    val sizes = mutableListOf<Int>()
    for (i in 0 until g.rows * g.cols) {
        if (seen[i] || g.at(i / g.cols, i % g.cols) == '#') continue
        var size = 0
        val stack = ArrayList<Int>()
        stack += i
        seen[i] = true
        while (stack.isNotEmpty()) {
            val cur = stack.removeAt(stack.size - 1)
            size++
            val r = cur / g.cols
            val c = cur % g.cols
            for ((dr, dc) in DIRS) {
                val nr = r + dr
                val nc = c + dc
                if (!g.inside(nr, nc)) continue
                val ni = nr * g.cols + nc
                if (seen[ni] || g.at(nr, nc) == '#') continue
                seen[ni] = true
                stack += ni
            }
        }
        sizes += size
    }
    return sizes.sortedDescending()
}

fun main() {
    val lines = listOf(
        "S..#....",
        ".#.#.##.",
        ".#...#..",
        ".####.#.",
        "......#E",
    )
    val g = Grid.parse(lines)
    println(g.rows to g.cols)
    println(g.render())
    val start = g.find('S')!!
    val end = g.find('E')
    println("start=$start end=$end")
    val (dist, reached) = bfs(g, start, 'E')
    println("reached=$reached reach=${countReachable(dist)} far=${longestPath(dist)}")
    val endIdx = end!!.first * g.cols + end.second
    println("dist to E = ${dist[endIdx]}")

    val blocked = Grid.parse(listOf("S#", "#E"))
    val (d2, r2) = bfs(blocked, blocked.find('S')!!, 'E')
    println("blocked reached=$r2 count=${countReachable(d2)}")

    println(floodRegions(g))
    println(floodRegions(Grid.parse(listOf("..#..", "#.#.#", "..#.."))))

    var rowsWithFree = 0
    outer@ for (r in 0 until g.rows) {
        for (c in 0 until g.cols) {
            if (g.at(r, c) == 'E') break@outer
            if (g.at(r, c) == '.') {
                rowsWithFree++
                continue@outer
            }
        }
    }
    println("rowsWithFree=$rowsWithFree")
}
