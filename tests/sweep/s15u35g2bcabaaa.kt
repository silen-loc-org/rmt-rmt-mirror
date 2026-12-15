@JvmInline
value class Tag(val name: String)

fun <X> pick(xs: List<X>, cmp: Comparator<X>): X = xs.minWith(cmp)

fun main() {
    val tags = listOf(Tag("b"), Tag("a"), Tag("c"))
    val byName: Comparator<Tag> = Comparator { a, b -> a.name.compareTo(b.name) }
    println(tags.sortedWith(byName.reversed()).map { it.name })
    println(pick(tags) { a, b -> a.name.compareTo(b.name) }.name)
    println(pick(tags) { a, b -> b.name.compareTo(a.name) }.name)
    println(byName.compare(tags[0], tags[1]))
}
