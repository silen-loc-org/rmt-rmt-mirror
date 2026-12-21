import java.util.ArrayDeque
import java.util.PriorityQueue

const val ROWS = 5
const val COLS = 6

val grid: Array<String> = arrayOf(
    "..#...",
    ".##.#.",
    "....#.",
    "#.#...",
    "..#.#."
)

data class Cell(val r: Int, val c: Int)

fun neighbors(cell: Cell): List<Cell> {
    val dirs = listOf(Cell(-1, 0), Cell(1, 0), Cell(0, -1), Cell(0, 1))
    return dirs
        .map { Cell(cell.r + it.r, cell.c + it.c) }
        .filter { it.r in 0 until ROWS && it.c in 0 until COLS }
        .filter { grid[it.r][it.c] != '#' }
}

fun bfs(start: Cell, goal: Cell): Int {
    val dist = Array(ROWS) { IntArray(COLS) { -1 } }
    val queue = ArrayDeque<Cell>()
    dist[start.r][start.c] = 0
    queue.add(start)
    while (queue.isNotEmpty()) {
        val cur = queue.poll()
        if (cur == goal) return dist[cur.r][cur.c]
        for (n in neighbors(cur)) {
            if (dist[n.r][n.c] == -1) {
                dist[n.r][n.c] = dist[cur.r][cur.c] + 1
                queue.add(n)
            }
        }
    }
    return -1
}

fun cheapest(weights: Array<IntArray>, from: Int, to: Int): Int {
    val best = IntArray(weights.size) { Int.MAX_VALUE }
    val pq = PriorityQueue<Pair<Int, Int>>(compareBy<Pair<Int, Int>> { it.first }.thenBy { it.second })
    best[from] = 0
    pq.offer(0 to from)
    while (pq.isNotEmpty()) {
        val (d, node) = pq.poll()
        if (d > best[node]) continue
        for (next in weights[node].indices) {
            val w = weights[node][next]
            if (w <= 0) continue
            val nd = d + w
            if (nd < best[next]) {
                best[next] = nd
                pq.offer(nd to next)
            }
        }
    }
    return if (best[to] == Int.MAX_VALUE) -1 else best[to]
}

fun main() {
    println("bfs a->b: " + bfs(Cell(0, 0), Cell(4, 5)))
    println("bfs blocked: " + bfs(Cell(0, 0), Cell(0, 2)))
    val w = arrayOf(
        intArrayOf(0, 4, 1, 0),
        intArrayOf(4, 0, 2, 5),
        intArrayOf(1, 2, 0, 8),
        intArrayOf(0, 5, 8, 0)
    )
    println("dijkstra 0->3: " + cheapest(w, 0, 3))
    println("dijkstra 0->2: " + cheapest(w, 0, 2))
    val order = mutableListOf<Int>()
    val q = ArrayDeque<Int>()
    q.push(1)
    q.push(2)
    q.addLast(3)
    while (q.isNotEmpty()) order += q.pollFirst()
    println("deque order: $order")
    println("peek empty: ${q.peekFirst()} ${q.peekLast()}")
}
