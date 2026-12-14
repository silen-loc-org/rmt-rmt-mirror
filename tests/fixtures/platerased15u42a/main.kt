import java.util.ArrayDeque

fun look(adj: Map<Int, String>, q: ArrayDeque<Int>): String? {
    val node = q.poll()
    return adj[node]
}

fun main() {
    val q = ArrayDeque<Int>()
    q.offer(2)
    println(look(mapOf(2 to "two"), q))
}
