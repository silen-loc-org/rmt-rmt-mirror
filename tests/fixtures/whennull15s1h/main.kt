class Prio<Range>(val ranges: List<Range>) {
    fun plain(offered: List<String>): String? = if (offered.size > ranges.size) offered[0] else null
}

inline fun <Range, Option : Any> Prio<Range>.pick(offered: List<Option>): Option? {
    return if (offered.size > ranges.size) offered[0] else null
}

fun c(p: Prio<String>?, bindings: List<String>): Int {
    val selected = when (p) { null -> null; else -> p.pick(bindings) }
    val x = selected?.length ?: 0
    val y = x + 1
    return y
}

fun d(p: Prio<String>?, bindings: List<String>): Int {
    val selected = when (val q = p) { null -> null; else -> q.pick(bindings) }
    val x = selected?.length ?: 0
    val y = x + 1
    return y
}

fun e(p: Prio<String>?, bindings: List<String>): String? {
    return when (p) { null -> null; else -> p.plain(bindings) }
}

fun f(p: Prio<String>?, bindings: List<String>): String {
    return when (p) { null -> ""; else -> p.pick(bindings) ?: "" }
}

fun g(p: Prio<String>?, bindings: List<String>): Int {
    val selected = if (p == null) null else p.pick(bindings)
    val x = selected?.length ?: 0
    val y = x + 1
    return y
}
