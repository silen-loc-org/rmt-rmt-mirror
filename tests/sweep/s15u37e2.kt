class Graph<T : Any>(private val directed: Boolean = false) {
    private val adj = LinkedHashMap<T, MutableList<Pair<T, Int>>>()

    fun edge(a: T, b: T, w: Int = 1): Graph<T> {
        adj.getOrPut(a) { mutableListOf() }.add(b to w)
        adj.getOrPut(b) { mutableListOf() }
        if (!directed) adj.getValue(b).add(a to w)
        return this
    }

    fun size(): Int = adj.size
}

fun link(m: HashMap<String, String>, k: String) {
    m.getOrPut(k) { "s" }
}

fun main() {
    val g = Graph<String>().edge("a", "b", 4).edge("b", "c")
    println(g.size())
    val lists = LinkedHashMap<String, MutableList<Int>>()
    lists.getOrPut("x") { mutableListOf() }
    println(lists)
    val m = HashMap<String, String>()
    link(m, "k")
    println(m)
}
