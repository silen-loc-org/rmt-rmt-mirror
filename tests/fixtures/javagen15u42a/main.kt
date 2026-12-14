import java.util.Collections

fun main() {
    println(Collections.frequency(listOf(1, 2, 1, 1), 1))
    val n: Int = 3
    println(Collections.frequency(listOf("a", "b"), "a"))
    println(Collections.frequency(listOf(n, 2), n))
    val m = mutableListOf(5, 3)
    println(Collections.frequency(m, 5))
    println(Collections.nCopies(3, "ab"))
}
