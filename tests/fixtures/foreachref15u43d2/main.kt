fun isOk(x: Int): Boolean = x > 1

fun twice(x: Int): Int = x * 2

fun longOf(x: Long): Long = x + 1L

fun half(x: Double): Double = x / 2.0

fun main() {
    listOf(1, 2).forEach(::println)
    val ints = listOf(1, 2, 3)
    println(ints.filter(::isOk))
    println(ints.map(::twice))
    listOf("a", "b").forEach(::println)
    listOf(5L, 6L).forEach(::println)
    println(listOf(5L, 6L).map(::longOf))
    println(listOf(1.5, 2.5).map(::half))
}
