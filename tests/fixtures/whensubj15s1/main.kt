class Lens<IN, OUT>(val get: (IN) -> OUT) {
    operator fun invoke(target: IN): OUT = get(target)
}

class Prio<R>(val ranges: List<R>)

inline fun <R, O : Any, I> Prio<R>.pick(offered: List<O>, match: (R, I) -> Boolean, by: (O) -> I): O? {
    ranges.forEach { r ->
        offered.forEach { o ->
            if (match(r, by(o))) return o
        }
    }
    return null
}

fun <R : Any, I : Any> select(
    acceptBy: Lens<String, Prio<R>?>,
    match: (R, I) -> Boolean,
    bindings: List<Pair<I, String>>
): (String) -> String = { request ->
    val selected = when (val prio = acceptBy(request)) {
        null -> bindings.first()
        else -> prio.pick(bindings, match, { it.first })
    }
    selected?.second ?: "none"
}

fun main() {
    val lens = Lens<String, Prio<String>?> { Prio(listOf(it)) }
    println(select(lens, { r: String, i: String -> r == i }, listOf("a" to "A"))("a"))
}
