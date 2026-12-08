class Prio<Range>(val ranges: List<Range>)

inline fun <Range, Option : Any> Prio<Range>.pick(offered: List<Option>, by: (Option) -> Int): Option? {
    return if (by(offered[0]) > ranges.size) offered[0] else null
}

fun ei(p: Pair<String, Int>?): Int {
    val x = p?.second ?: 0
    return x + 1
}

fun el(p: Pair<String, Long>?): Long {
    val x = p?.second ?: 0L
    return x + 1L
}

fun eb(p: Pair<String, Boolean>?): Boolean {
    val x = p?.second ?: false
    return !x
}

fun ec(s: String?): Int {
    val x = s?.length ?: 0
    return x + 1
}

fun en(p: Pair<String, Int>?): Int? {
    val y: Int? = p?.second
    return y
}

fun e(p: Prio<String>, bindings: List<Pair<String, Int>>): Int {
    val selected = p.pick(bindings) { it.second }
    val x = selected?.second ?: 0
    val y = x + 1
    return y
}
