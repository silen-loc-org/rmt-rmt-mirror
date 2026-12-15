// A SAM conversion (Java Comparator) of a lambda over a value class over a reference (String) and over a primitive
// (Int, Long), non-null and nullable, as parameter of a generic function.
@JvmInline
value class Tag(val name: String)

@JvmInline
value class Rank(val level: Int)

@JvmInline
value class Big(val v: Long)

fun <T> sortDescending(xs: List<T>, cmp: Comparator<T>): List<T> = xs.sortedWith(cmp.reversed())

fun <T> minWith(xs: List<T>, cmp: Comparator<T>): T? = xs.minWithOrNull(cmp)

fun <T> firstBy(xs: List<T>, cmp: Comparator<T>): T = xs.sortedWith(cmp).first()

fun main() {
    val tags = listOf(Tag("b"), Tag("a"), Tag("c"))
    println(sortDescending(tags) { a, b -> a.name.compareTo(b.name) }.map { it.name })
    println(minWith(tags) { a, b -> b.name.compareTo(a.name) }?.name)
    println(firstBy(tags) { a, b -> a.name.compareTo(b.name) }.name)
    val maybes: List<Tag?> = listOf(Tag("x"), null, Tag("y"))
    println(sortDescending(maybes) { a, b -> (a?.name ?: "").compareTo(b?.name ?: "") }.map { it?.name })
    println(minWith(maybes) { a, b -> (b?.name ?: "").compareTo(a?.name ?: "") }?.name)
    val ranks: List<Rank?> = listOf(Rank(3), null, Rank(1))
    println(sortDescending(ranks) { a, b -> (a?.level ?: 0).compareTo(b?.level ?: 0) }.map { it?.level })
    println(minWith(ranks) { a, b -> (b?.level ?: 0).compareTo(a?.level ?: 0) }?.level)
    val bigs = listOf(Big(3L), Big(1L))
    println(sortDescending(bigs) { a, b -> a.v.compareTo(b.v) }.map { it.v })
    println(minWith(bigs) { a, b -> b.v.compareTo(a.v) }?.v)
}
