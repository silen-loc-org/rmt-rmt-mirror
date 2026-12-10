// Route planning on a small graph: an adjacency Map of sorted lists, BFS with ArrayDeque, DFS with an
// explicit stack, shortest path by a simple Dijkstra over a priority list, cycle detection with a labelled
// loop, and a Graph class with an invoke operator returning neighbours.
data class Edge(val to: String, val cost: Int)

class Graph {
    private val adj = sortedMapOf<String, MutableList<Edge>>()

    fun connect(a: String, b: String, cost: Int) {
        adj.getOrPut(a) { mutableListOf() }.add(Edge(b, cost))
        adj.getOrPut(b) { mutableListOf() }.add(Edge(a, cost))
    }

    operator fun invoke(node: String): List<Edge> = adj[node].orEmpty().sortedBy { it.to }

    val nodes: Set<String> get() = adj.keys

    fun bfs(start: String): List<String> {
        val seen = linkedSetOf(start)
        val queue = ArrayDeque(listOf(start))
        while (queue.isNotEmpty()) {
            val n = queue.removeFirst()
            for (e in invoke(n)) {
                if (seen.add(e.to)) queue.addLast(e.to)
            }
        }
        return seen.toList()
    }

    fun dfs(start: String): List<String> {
        val order = mutableListOf<String>()
        val visited = HashSet<String>()
        val stack = ArrayDeque<String>()
        stack.addLast(start)
        while (stack.isNotEmpty()) {
            val n = stack.removeLast()
            if (!visited.add(n)) continue
            order.add(n)
            for (e in invoke(n).asReversed()) {
                if (e.to !in visited) stack.addLast(e.to)
            }
        }
        return order
    }

    fun shortest(from: String, to: String): Pair<Int, List<String>>? {
        val dist = HashMap<String, Int>()
        val prev = HashMap<String, String>()
        val todo = mutableListOf(from)
        dist[from] = 0
        while (todo.isNotEmpty()) {
            val cur = todo.minWith(compareBy<String> { dist[it] ?: Int.MAX_VALUE }.thenBy { it })
            todo.remove(cur)
            for (e in invoke(cur)) {
                val nd = dist.getValue(cur) + e.cost
                if (nd < (dist[e.to] ?: Int.MAX_VALUE)) {
                    dist[e.to] = nd
                    prev[e.to] = cur
                    if (e.to !in todo) todo.add(e.to)
                }
            }
        }
        val total = dist[to] ?: return null
        val path = ArrayList<String>()
        var step: String? = to
        while (step != null) {
            path.add(0, step)
            step = prev[step]
        }
        return total to path
    }

    fun hasCycle(): Boolean {
        val seen = HashSet<String>()
        found@ for (start in nodes) {
            if (start in seen) continue@found
            val parent = HashMap<String, String?>()
            val stack = ArrayDeque<String>()
            stack.addLast(start)
            parent[start] = null
            while (stack.isNotEmpty()) {
                val n = stack.removeLast()
                seen.add(n)
                for (e in invoke(n)) {
                    if (e.to == parent[n]) continue
                    if (e.to in parent) return true
                    parent[e.to] = n
                    stack.addLast(e.to)
                }
            }
        }
        return false
    }
}

fun main() {
    val g = Graph()
    g.connect("a", "b", 4)
    g.connect("a", "c", 1)
    g.connect("c", "b", 2)
    g.connect("b", "d", 5)
    g.connect("d", "e", 3)
    println(g.nodes)
    println(g("a").map { it.to })
    println(g.bfs("a"))
    println(g.dfs("a"))
    println(g.shortest("a", "e"))
    println(g.shortest("e", "a")?.first)
    println(g.shortest("a", "zz"))
    println(g.hasCycle())
    val tree = Graph()
    tree.connect("x", "y", 1)
    tree.connect("y", "z", 1)
    println(tree.hasCycle())
    tree.connect("z", "x", 1)
    println(tree.hasCycle())
    println(tree.bfs("z"))
}
