// A platform Int! local (from ArrayDeque.poll) given to the erased K of Map<Int, _>.get: passed as its wrapper.
import java.util.ArrayDeque

fun look(adj: Map<Int, String>, q: ArrayDeque<Int>): String? {
    val node = q.poll()
    return adj[node]
}

fun main() {
    val q = ArrayDeque<Int>()
    q.offer(2)
    println(look(mapOf(2 to "two"), q))
    println(look(mapOf(3 to "three"), q))
    val words = ArrayDeque<String>()
    words.offer("x")
    val arr = java.util.Arrays.copyOfRange(intArrayOf(4, 2, 8, 6), 1, 3)
    println(arr.contentToString())
}
