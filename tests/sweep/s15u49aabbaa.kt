fun fail(m: String): Nothing = throw IllegalStateException(m)

fun pick(values: List<Any?>): Any {
    println(values.filterNotNull().map { it.toString() })
    val first: Any = values.firstOrNull { it is Char } ?: "x"
    val second: Any = values.lastOrNull { it is String } ?: fail("none")
    println(first)
    return second
}

fun main() {
    val values: List<Any?> = listOf(1, 'a', null, "s")
    println(pick(values))
    println(pick(listOf(null, "t", 2L)).toString().length)
    val m = values.map { it.toString() }
    val third: String = m.firstOrNull { it.length > 3 } ?: "none"
    println(third + m.size)
}
