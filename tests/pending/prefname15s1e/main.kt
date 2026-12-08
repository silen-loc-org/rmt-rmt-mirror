class Prio<Range>(val ranges: List<Range>)

inline fun <Range, Option : Any, OptionId> Prio<Range>.preferredBy(
    offered: List<Option>,
    match: (Range, OptionId) -> Boolean,
    by: (Option) -> OptionId
): Option? {
    ranges.forEach { qr ->
        offered.forEach { o ->
            if (match(qr, by(o))) return o
        }
    }
    return null
}

fun negotiate(
    acceptBy: (String) -> Prio<String>?,
    match: (String, String) -> Boolean,
    bindings: List<Pair<String, Int>>
): (String) -> Int {
    return { request ->
        val selected = when (val priorityList = acceptBy(request)) {
            null -> bindings.first()
            else -> priorityList.preferredBy(bindings, match, { it.first })
        }
        val result = when (selected) {
            null -> 0
            else -> {
                val (id, n) = selected
                id.length + n
            }
        }
        result
    }
}
