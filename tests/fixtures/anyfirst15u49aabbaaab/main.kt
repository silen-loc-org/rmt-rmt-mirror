fun pick(values: List<Any?>): Any? {
    val first: Any? = values.filterIsInstance<String>().firstOrNull { it.isNotEmpty() }
    return first
}

fun main() {
    val values: List<Any?> = listOf(1, "a", null, "")
    println(pick(values))
    println(pick(listOf(1)))
}
