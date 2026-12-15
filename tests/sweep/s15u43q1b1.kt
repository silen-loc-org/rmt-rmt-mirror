// Row 15u43q1b1: a constant or a default argument after an inline call argument (`h(xs.sumOf { it }, 2)`,
// `h(xs.sumOf { it })` with a default `y`) marks the call's line at it, as kotlinc does.
fun h(x: Int, y: Int = 1): Int = x + y
fun g(x: Int): Int = x + 1

fun main() {
    val items = listOf(1, 2, 3)
    val sb = StringBuilder()
    sb.append("a").append(h(items.sumOf { it }))
    println(sb)
    println("x" + h(items.count { it > 1 }, 2).toString())
    sb.append("b").append(g(items.sumOf { it }))
    println(sb)
    sb.append("c").append(h(items.sumOf { it }, 5))
    println(sb)
}
