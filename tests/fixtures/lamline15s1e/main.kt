inline fun <O, I> pick(o: O, by: (O) -> I): I = by(o)

fun g(p: Pair<String, Int>): Int = pick(p) { it.first }.length

fun k(p: Pair<String, Int>): String = pick(p) { it.first }.uppercase()

fun m(p: Pair<String, Int>): Int = pick(p) { it.second } + 1
