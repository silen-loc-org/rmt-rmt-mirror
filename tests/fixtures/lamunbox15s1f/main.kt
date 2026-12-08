class Prio<Range>(val ranges: List<Range>)

inline fun <Range, Option : Any> Prio<Range>.pick(offered: List<Option>, by: (Option) -> Int): Option? {
    return if (by(offered[0]) > ranges.size) offered[0] else null
}

fun e(p: Prio<String>, bindings: List<Pair<String, Int>>): Int {
    val selected = p.pick(bindings) { it.second }
    return if (selected == null) 0 else 1
}
