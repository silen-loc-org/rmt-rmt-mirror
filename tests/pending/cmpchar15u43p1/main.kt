// compareBy over a boxed Char, Int and Long selector: the lambda's boxed result gets its cast
// with no extra line entry (row 15u43p1).
fun main() {
    val cs = listOf('c', 'A', 'b')
    println(cs.sortedWith(compareBy<Char> { it.lowercaseChar() }))
    val ns = listOf(3, 1, 2)
    println(ns.sortedWith(compareBy<Int> { it + 1 }))
    val ls = listOf(3L, 1L, 2L)
    println(ls.sortedWith(compareBy<Long> { it * 2 }))
}
