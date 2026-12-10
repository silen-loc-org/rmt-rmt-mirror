// Inline markers of a local's initializer: a non-inline lambda before an inline call takes a number of the local's markers.
fun main() {
    val xs = listOf(1, 2, 3)
    val a = xs.asSequence().filter { it > 1 }.groupBy { it % 2 }.mapValues { (_, v) -> v.map { it * 2 } }
    val b = xs.filter { it > 1 }.groupBy { it % 2 }.mapValues { (_, v) -> v.map { it * 2 } }
    val c = xs.asSequence().groupBy { it % 2 }.mapValues { (_, v) -> v.size }
    val d = xs.asSequence().map { it + 1 }.groupBy { it % 2 }.mapValues { (_, v) -> v.size }
    println(a)
    println(b)
    println(c)
    println(d)
}
