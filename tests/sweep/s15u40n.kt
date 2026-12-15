// Counts over a Collection parameter: the inlined `count { }` tests `this is Collection` on a non-null receiver.
fun countNulls(items: Collection<*>): Int = items.count { it == null }
fun countBig(items: Collection<Long>): Int = items.count { it > 10L }
fun countSet(items: Set<String>): Int = items.count { it.isNotEmpty() }
fun countMut(items: MutableCollection<Int>): Int = items.count { it % 2 == 0 }
fun countList(items: List<Char>): Int = items.count { it == 'a' }

fun main() {
    println(countNulls(listOf(1, null, null)))
    println(countNulls(emptyList<String>()))
    println(countBig(listOf(5L, 11L, 42L)))
    println(countSet(setOf("", "x")))
    println(countMut(mutableListOf(1, 2, 4)))
    println(countList(listOf('a', 'b')))
}
