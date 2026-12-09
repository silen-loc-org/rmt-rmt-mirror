// `for (x in span)` over a user `Iterable<Int>` with no type arguments of its own: the element is the Int of
// its supertype `Iterable<Int>` (kotlinc: `Span.iterator()`, then `next()` unboxed as `Number.intValue`).
class Span(val from: Int, val to: Int) : Iterable<Int> {
    override fun iterator(): Iterator<Int> = (from..to).toList().iterator()
}

fun main() {
    val span = Span(5, 8)
    var total = 0
    for (x in span) total += x
    println(total)
    for (x in span) println(x * 2)
}
