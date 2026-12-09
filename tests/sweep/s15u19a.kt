data class U(val n: String, val a: Int)

fun main() {
    val xs = mutableListOf(U("b", 2), U("a", 2), U("c", 1))
    xs.sortWith(compareBy({ it.a }, { it.n }))
    println(xs.map { it.n })
    val pq = java.util.PriorityQueue<Int>(compareByDescending { it })
    pq.addAll(listOf(3, 9, 1))
    println(pq.poll())
}
