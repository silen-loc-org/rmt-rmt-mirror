fun h(x: Int, y: Int = 1): Int = x + y
fun g(x: Int): Int = x + 1

fun main() {
    val items = listOf(1, 2, 3)
    val sb = StringBuilder()
    sb.append("a").append(h(items.sumOf { it }))
    println(sb)
    val a = "x"
    println(a + h(items.count { it > 1 }, 2).toString())
    sb.append("a").append(g(items.sumOf { it }))
    println(sb)
    sb.append("b").append(h(items.sumOf { it }, 2))
    println(sb)
    sb.append("c").append(h(items.sumOf { it }))
    println(sb)
}
