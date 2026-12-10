// Graph search: BFS, DFS with recursion, topological order, and shortest paths with a priority queue.
import java.util.PriorityQueue

class Graph<T : Any>(private val directed: Boolean = false) {
    private val adj = LinkedHashMap<T, MutableList<Pair<T, Int>>>()

    fun edge(a: T, b: T, w: Int = 1): Graph<T> {
        adj.getOrPut(a) { mutableListOf() }.add(b to w)
        adj.getOrPut(b) { mutableListOf() }
        if (!directed) adj.getValue(b).add(a to w)
        return this
    }

    fun nodes(): Set<T> = adj.keys

    fun neighbors(n: T): List<T> = adj[n]?.map { it.first } ?: emptyList()

    fun bfs(start: T): List<T> {
        val seen = mutableSetOf(start)
        val queue = ArrayDeque<T>()
        queue.add(start)
        val order = mutableListOf<T>()
        while (queue.isNotEmpty()) {
            val cur = queue.removeFirst()
            order.add(cur)
            for (nb in neighbors(cur)) {
                if (seen.add(nb)) queue.addLast(nb)
            }
        }
        return order
    }

    fun dfs(start: T): List<T> {
        val out = mutableListOf<T>()
        fun visit(n: T) {
            if (n in out) return
            out.add(n)
            for (nb in neighbors(n)) visit(nb)
        }
        visit(start)
        return out
    }

    fun topo(): List<T>? {
        val indeg = HashMap<T, Int>()
        for (n in adj.keys) indeg.putIfAbsent(n, 0)
        for ((_, outs) in adj) for ((b, _) in outs) indeg[b] = indeg.getValue(b) + 1
        val ready = ArrayDeque(adj.keys.filter { indeg.getValue(it) == 0 })
        val res = mutableListOf<T>()
        while (ready.isNotEmpty()) {
            val n = ready.removeFirst()
            res.add(n)
            for (nb in neighbors(n)) {
                indeg[nb] = indeg.getValue(nb) - 1
                if (indeg.getValue(nb) == 0) ready.addLast(nb)
            }
        }
        return if (res.size == adj.size) res else null
    }

    fun shortest(src: T): Map<T, Int> {
        val dist = HashMap<T, Int>()
        val pq = PriorityQueue<Pair<T, Int>>(compareBy<Pair<T, Int>> { it.second })
        pq.add(src to 0)
        while (pq.isNotEmpty()) {
            val (n, d) = pq.poll()
            if (dist.containsKey(n)) continue
            dist[n] = d
            for ((nb, w) in adj[n].orEmpty()) if (!dist.containsKey(nb)) pq.add(nb to d + w)
        }
        return dist
    }
}

fun main() {
    val g = Graph<String>()
        .edge("a", "b", 4).edge("a", "c", 1).edge("c", "b", 2).edge("b", "d", 5).edge("c", "d", 8)
    println(g.nodes())
    println(g.bfs("a"))
    println(g.dfs("a"))
    println(g.shortest("a"))
    val dag = Graph<Int>(directed = true).edge(1, 2).edge(1, 3).edge(3, 2).edge(2, 4)
    println(dag.topo())
    val cyc = Graph<Int>(directed = true).edge(1, 2).edge(2, 1)
    println(cyc.topo())
    println(dag.neighbors(1).size)
}
