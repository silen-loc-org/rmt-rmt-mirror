fun pick(values: List<Any?>): CharSequence {
    val first: CharSequence = values.filterIsInstance<String>().firstOrNull { it.isNotEmpty() }!!
    return first
}

fun main() {
    val values: List<Any?> = listOf(1, 'a', null, "s", "")
    println(pick(values))
}
