internal typealias Params = Map<String, String>

private typealias Names = List<String>

typealias Open = Set<Int>

@Deprecated("x")
internal typealias Old = Map<Int, Int>

internal fun parse(p: Params): Int = p.size

private fun names(n: Names): Int = n.size

fun open(o: Open): Int = o.size + names(listOf()) + parse(mapOf())
