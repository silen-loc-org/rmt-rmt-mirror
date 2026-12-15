@JvmInline
value class Tag(val name: String)

fun <T> sortDescending(xs: List<T>, cmp: Comparator<T>): List<T> = xs.sortedWith(cmp.reversed())

fun <T> minWith(xs: List<T>, cmp: Comparator<T>): T? = xs.minWithOrNull(cmp)

fun main() {
    val tags = listOf(Tag("b"), Tag("a"), Tag("c"))
    println(sortDescending(tags) { a, b -> a.name.compareTo(b.name) }.map { it.name })
    println(minWith(tags) { a, b -> b.name.compareTo(a.name) }?.name)
    println(sortDescending(tags) { a, b -> b.name.compareTo(a.name) }.map { it.name })
}
