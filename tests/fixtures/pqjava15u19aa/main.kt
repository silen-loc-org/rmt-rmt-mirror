import java.util.PriorityQueue

fun main() {
    val e = PriorityQueue<Int>(compareBy { it })
    println(e.size)
}
