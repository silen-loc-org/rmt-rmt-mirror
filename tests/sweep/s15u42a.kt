// Java Collections.frequency over read-only lists passed directly: the platform Collection<?> parameter takes a List.
import java.util.Collections

fun count(xs: List<Int>, k: Int): Int = Collections.frequency(xs, k)

fun main() {
    println(Collections.frequency(listOf(1, 2, 1, 1), 1))
    println(Collections.frequency(listOf("a", "b", "a"), "a"))
    println(count(listOf(4, 4, 5), 4))
    val words = mutableListOf("x", "y", "x")
    println(Collections.frequency(words, "x"))
    println(Collections.frequency(listOf(1.5, 2.5), 2.5))
    println(Collections.binarySearch(listOf(1, 4, 9, 16), 9))
}
