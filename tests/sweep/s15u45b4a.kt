// Generic selectors whose lambda returns a Comparable type parameter: maxByOrNull, minByOrNull, and compareBy with a generic key.
open class Named(val name: String, val rank: Int)

class Rec(name: String, rank: Int, val tag: String) : Named(name, rank)

fun <T : Named> loudest(items: Collection<T>): String? =
    items.maxByOrNull { it.name }?.name?.uppercase()

fun <T : Named> lowest(items: List<T>): Int? =
    items.minByOrNull { it.rank }?.rank

fun <T : Rec> tagOf(items: Iterable<T>): String =
    items.maxByOrNull { it.tag }?.tag ?: "none"

fun <T : Named> sortedNames(items: List<T>): List<String> =
    items.sortedWith(compareBy<T> { it.name }.thenBy { it.rank }).map { it.name }

fun main() {
    val recs = listOf(Rec("zed", 3, "b"), Rec("amy", 1, "c"), Rec("max", 2, "a"))
    println(loudest(recs))
    println(loudest(emptyList<Rec>()))
    println(lowest(recs))
    println(tagOf(recs))
    println(tagOf(emptyList<Rec>()))
    println(sortedNames(recs))
    val cmp = compareBy<Rec> { it.rank }
    println(recs.minWithOrNull(cmp)?.name)
    println(recs.maxByOrNull { it.tag.length + it.rank }?.name)
}
