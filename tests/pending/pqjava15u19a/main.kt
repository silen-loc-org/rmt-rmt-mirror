import java.util.PriorityQueue
fun take(c: Comparator<in Int>): Int = c.compare(1, 2)
fun takeOut(c: Comparator<Int>): Int = c.compare(1, 2)
fun main() {
    println(take(compareBy { it }))
    println(takeOut(compareBy { it }))
    val c: Comparator<in Int> = compareBy { it }
    println(c.compare(1, 2))
    val e = PriorityQueue<Int>(compareBy { it })
    println(e.size)
}
