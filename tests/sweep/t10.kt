fun main() { val xs: List<Any> = listOf(1, "a", 2.0, "b"); println(xs.filterIsInstance<String>()); println(listOf("1", "x", "3").mapNotNull { it.toIntOrNull() }) }
