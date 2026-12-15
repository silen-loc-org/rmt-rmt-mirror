@JvmInline
value class Rank(val level: Int)

fun <T> sortDescending(xs: List<T>, cmp: Comparator<T>): List<T> = xs.sortedWith(cmp.reversed())

fun main() {
    println(sortDescending(listOf(Rank(3), Rank(1))) { a, b -> a.level.compareTo(b.level) }.map { it.level })
}
