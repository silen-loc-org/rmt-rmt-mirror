fun fail(m: String): Nothing = throw IllegalStateException(m)

fun elvisOr() {
    val values: List<Any?> = listOf(1, 'a', null, "s")
    println(values.filterNotNull().map { it.toString() })
    val first: Any = values.firstOrNull { it is Char } ?: "x"
    println(first)
}

fun elvisFail() {
    val values: List<Any?> = listOf(1, 'a', null, "s")
    println(values.filterNotNull().map { it.toString() })
    val first: Any = values.firstOrNull { it is Char } ?: fail("none")
    println(first)
}

fun main() {
    elvisOr()
    elvisFail()
}
