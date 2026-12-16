fun pick(values: List<Any?>): CharSequence {
    val first: CharSequence = values.filterIsInstance<String>().firstOrNull { it.isNotEmpty() } ?: "x"
    return first
}

fun main() {
    val values: List<Any?> = listOf(1, 'a', null, "s", "")
    println(values.filterNotNull().map { it.toString() })
    println(pick(values))
    println(pick(listOf(1, "", null)))
}
