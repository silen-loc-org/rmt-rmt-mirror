import java.util.PriorityQueue

fun main() {
    val pq = PriorityQueue<Int>(compareByDescending { it })
    pq.addAll(listOf(3, 9, 1))
    println(pq.poll())
    println(pq.poll())
}
