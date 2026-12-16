fun firstText(values: List<Any?>): CharSequence {
    val first: CharSequence = values.filterIsInstance<String>().firstOrNull { it.isNotEmpty() }!!
    return first
}

fun firstAny(values: List<Any?>): Any {
    val first: Any = values.filterIsInstance<String>().firstOrNull { it.length > 1 }!!
    return first
}

fun main() {
    println(firstText(listOf(1, 'a', null, "s", "")))
    println(firstText(listOf("", "ab")))
    println(firstAny(listOf(1, "x", "yz")))
    val n: CharSequence = listOf("q").firstOrNull { it.length == 1 }!!
    println(n.length)
}
