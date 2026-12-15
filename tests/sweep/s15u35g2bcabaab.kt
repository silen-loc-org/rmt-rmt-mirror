@JvmInline
value class Tag(val name: String)

@JvmInline
value class Num(val raw: Int)

fun main() {
    val tags = listOf(Tag("b"), Tag("a"), Tag("c"))
    val cmp: Comparator<Tag> = Comparator { a, b -> a.name.compareTo(b.name) }
    println(tags.sortedWith(cmp.reversed()).map { it.name })
    println(tags.sortedWith(Comparator { a, b -> b.name.length - a.name.length }).map { it.name })
    val nums = listOf(Num(3), Num(1), Num(2))
    println(nums.sortedBy { it.raw }.map { it.raw })
}
