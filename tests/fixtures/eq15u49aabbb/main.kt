fun fail(m: String): Nothing = throw IllegalStateException(m)
fun main() {
    val list: List<Any?> = listOf(null, 1, "x", null, 'c')
    val x: Any = list[4] ?: fail("no char")
    println(x == 'c')
}
