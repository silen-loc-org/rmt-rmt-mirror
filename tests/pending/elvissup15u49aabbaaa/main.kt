fun sup() {
    val values: List<Any?> = listOf(1, 'a', null, "s")
    println(values.filterNotNull().map { it.toString() })
    val first: CharSequence = values.filterIsInstance<String>().firstOrNull { it.isNotEmpty() } ?: "x"
    println(first)
}

fun main() {
    sup()
}
