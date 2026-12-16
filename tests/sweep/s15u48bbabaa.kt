fun pick(values: List<Any?>): Any? {
    val first: Any? = values.filterIsInstance<String>().firstOrNull { it.isNotEmpty() }
    return first
}

fun pickAnyB(values: List<Any?>): Any? {
    val first: Any = values.filterIsInstance<String>().firstOrNull { it.isNotEmpty() } ?: "none"
    return first
}

fun main() {
    val values: List<Any?> = listOf(1, 'a', null, "s", "")
    println(pick(values))
    println(pick(listOf(1, "", null)))
    println(pick(listOf(1, "")) == null)
    println(pickAnyB(values))
}
