import java.util.stream.IntStream

fun main() {
    val a = intArrayOf(3, 4)
    println(IntStream.of(1, 2).sum())
    println(IntStream.of(*a).sum())
    println(java.util.Arrays.asList(1, 2))
    println(java.util.Arrays.asList("a", "b"))
    println(java.util.stream.Stream.of(1, 2).count())
}
