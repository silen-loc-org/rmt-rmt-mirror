// Row 15u38v1: a spread of an inline call in a `let` lambda after a nested `listOf`: the temporaries of the
// nested vararg array are not released, so the next local is one slot too high (found by the b18 sweep program).
fun sumAll(vararg xs: Int): Int {
    var s = 0
    for (x in xs) s += x
    return s
}

fun main() {
    val lists = listOf(listOf(1, 2), listOf(3))
    println(lists.flatMap { it }.let { sumAll(*it.toIntArray()) })
}
