interface SimpleRange<T> {
    fun matches(o: T): Boolean
}

data class Weighted<T>(val range: T, val priority: Double)

data class PriorityList<T>(val ranges: List<Weighted<T>>)

inline fun <Range, Option : Any, OptionId> PriorityList<Range>.preferred(
    offered: List<Option>,
    match: (Range, OptionId) -> Boolean,
    by: (Option) -> OptionId
): Option? {
    ranges.forEach { qr ->
        offered.forEach { o ->
            if (match(qr.range, by(o))) return o
        }
    }
    return null
}

fun <Range, Option : Any> PriorityList<Range>.preferred(offered: List<Option>): Option?
where Range : SimpleRange<Option> =
    preferred(offered, { r, o -> r.matches(o) }, { it })

class Named(val name: String) : SimpleRange<String> {
    override fun matches(o: String) = name == o
}

fun main() {
    val list = PriorityList(listOf(Weighted(Named("a"), 1.0), Weighted(Named("b"), 0.5)))
    println(list.preferred(listOf("b", "c")))
}
