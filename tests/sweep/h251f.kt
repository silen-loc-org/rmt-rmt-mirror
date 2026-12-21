import java.util.PriorityQueue

data class Edge(val to: String, val weight: Int)

class Graph {
    private val adj = HashMap<String, MutableList<Edge>>()

    fun addEdge(from: String, to: String, weight: Int, undirected: Boolean = true) {
        adj.getOrPut(from) { mutableListOf() }.add(Edge(to, weight))
        if (undirected) adj.getOrPut(to) { mutableListOf() }.add(Edge(from, weight))
        else adj.getOrPut(to) { mutableListOf() }
    }

    val nodes: List<String> get() = adj.keys.sorted()

    fun neighbours(n: String): List<Edge> = adj[n].orEmpty().sortedBy { it.to }

    fun bfs(start: String): List<String> {
        val seen = mutableSetOf(start)
        val order = mutableListOf<String>()
        val queue = ArrayDeque<String>()
        queue.addLast(start)
        while (queue.isNotEmpty()) {
            val cur = queue.removeFirst()
            order += cur
            for (e in neighbours(cur)) {
                if (seen.add(e.to)) queue.addLast(e.to)
            }
        }
        return order
    }

    fun dfs(start: String): List<String> {
        val out = ArrayList<String>()
        fun visit(n: String, seen: MutableSet<String>) {
            if (!seen.add(n)) return
            out.add(n)
            for (e in neighbours(n)) visit(e.to, seen)
        }
        visit(start, HashSet())
        return out
    }

    fun dijkstra(src: String): Map<String, Int> {
        val dist = HashMap<String, Int>()
        val pq = PriorityQueue<Pair<Int, String>>(compareBy<Pair<Int, String>>({ it.first }, { it.second }))
        pq.add(0 to src)
        while (pq.isNotEmpty()) {
            val (d, n) = pq.poll()
            if (dist.containsKey(n)) continue
            dist[n] = d
            for (e in neighbours(n)) {
                if (!dist.containsKey(e.to)) pq.add((d + e.weight) to e.to)
            }
        }
        return dist
    }

    fun components(): Int {
        val seen = HashSet<String>()
        var count = 0
        for (n in nodes) {
            if (n in seen) continue
            count++
            seen.addAll(bfs(n))
        }
        return count
    }
}

fun topoSort(deps: Map<String, List<String>>): List<String>? {
    val indeg = mutableMapOf<String, Int>()
    for ((k, vs) in deps) {
        indeg.putIfAbsent(k, 0)
        for (v in vs) indeg[v] = (indeg[v] ?: 0) + 1
    }
    val ready = java.util.TreeSet(indeg.filterValues { it == 0 }.keys)
    val out = mutableListOf<String>()
    while (ready.isNotEmpty()) {
        val n = ready.first()
        ready.remove(n)
        out += n
        for (v in deps[n].orEmpty()) {
            val left = indeg.getValue(v) - 1
            indeg[v] = left
            if (left == 0) ready.add(v)
        }
    }
    return if (out.size == indeg.size) out else null
}

fun main() {
    val g = Graph()
    g.addEdge("a", "b", 4)
    g.addEdge("a", "c", 1)
    g.addEdge("c", "b", 2)
    g.addEdge("b", "d", 5)
    g.addEdge("c", "d", 8)
    g.addEdge("d", "e", 3)
    g.addEdge("x", "y", 7)
    g.addEdge("p", "q", 1, undirected = false)
    println("nodes=${g.nodes}")
    println("bfs a=${g.bfs("a")}")
    println("dfs a=${g.dfs("a")}")
    println("dist a=${g.dijkstra("a").toSortedMap()}")
    println("dist x=${g.dijkstra("x")}")
    println("components=${g.components()}")
    println("q->p reachable: ${g.bfs("q")}")
    val deps = mapOf(
        "core" to listOf("util", "io"),
        "util" to listOf("app"),
        "io" to listOf("app"),
        "app" to emptyList(),
    )
    println("topo=${topoSort(deps)}")
    val cyclic = mapOf("a" to listOf("b"), "b" to listOf("a"))
    println("cyclic=${topoSort(cyclic)}")
    val pq = PriorityQueue<Int>(reverseOrder())
    listOf(5, 1, 9, 3).forEach { pq.offer(it) }
    val drained = generateSequenceFree(pq)
    println(drained)
}

fun generateSequenceFree(pq: PriorityQueue<Int>): List<Int> {
    val out = mutableListOf<Int>()
    while (true) {
        val top = pq.poll() ?: break
        out.add(top)
    }
    return out
}
