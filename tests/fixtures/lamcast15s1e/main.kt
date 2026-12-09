fun f(xs: List<Pair<String, Int>>): List<String> = xs.map { it.first }

inline fun <O, I> pick(o: O, by: (O) -> I): I = by(o)

fun g(p: Pair<String, Int>): Int = pick(p) { it.first }.length

fun h(p: Pair<String, Int>, m: (String) -> Boolean): Boolean = m(pick(p) { it.first })
