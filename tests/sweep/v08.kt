fun main() { val x: Any = listOf(1); val s = when (x) { is List<*> -> "list ${x.size}"; is Map<*, *> -> "map"; else -> "?" }; println(s) }
