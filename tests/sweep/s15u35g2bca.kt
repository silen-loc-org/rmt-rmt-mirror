// A SAM conversion (Java Comparator) of a lambda over a value class over Int: the lambda takes the values directly.
@JvmInline
value class Rank(val level: Int)

fun <T> sortDescending(xs: List<T>, cmp: Comparator<T>): List<T> = xs.sortedWith(cmp.reversed())

fun <T> minWith(xs: List<T>, cmp: Comparator<T>): T? = xs.minWithOrNull(cmp)

fun main() {
    val ranks = listOf(Rank(3), Rank(1), Rank(2))
    println(sortDescending(ranks) { a, b -> a.level.compareTo(b.level) }.map { it.level })
    println(minWith(ranks) { a, b -> b.level.compareTo(a.level) }?.level)
}
