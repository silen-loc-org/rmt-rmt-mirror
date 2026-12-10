class Graph<T : Any>(private val directed: Boolean = false) {
    private val adj = LinkedHashMap<T, MutableList<T>>()

    fun neighbors(n: T): List<T> = adj.getValue(n)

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

    fun size(): Int = adj.size + if (directed) 1 else 0
}

fun main() {
    println(Graph<String>().dfs("a"))
}
