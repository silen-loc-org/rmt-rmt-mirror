// sortedBy with a `!!` selector over a nullable String, a String selector, an Int selector and a Char
// selector: the comparator copies take the line of the selector's `Comparable` cast (row 15u43p).
data class Item(val name: String?, val n: Int, val c: Char)

fun main() {
    val items = listOf(Item("pear", 2, 'x'), Item("Apple", 1, 'Y'), Item("fig", 3, 'z'))
    println(items.sortedBy { it.name!!.lowercase() }.map { it.name })
    println(items.sortedBy { it.name }.map { it.n })
    println(items.sortedBy { it.n }.map { it.c })
    println(items.sortedBy { it.c.lowercaseChar() }.map { it.name })
    val cs = listOf('c', 'A', 'b')
    println(cs.sortedWith(compareBy<Char> { it.lowercaseChar() }))
}
