@JvmInline
value class Tag(val name: String)

fun main() {
    val tags = listOf(Tag("b"), Tag("a"), Tag("c"))
    val cmp: Comparator<Tag> = Comparator { a, b -> a.name.compareTo(b.name) }
    println(tags.sortedWith(cmp.reversed()).map { it.name })
}
