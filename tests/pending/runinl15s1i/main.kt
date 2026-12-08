class Prio<Range>(val ranges: List<Range>)

inline fun <Range, Option : Any> Prio<Range>.pick(offered: List<Option>): Option? {
    return if (offered.size > ranges.size) offered[0] else null
}

fun plainCall(): Int = 3

inline fun <T> g2(g: () -> T): T = g()

fun b(p: Prio<String>, bindings: List<String>): Int {
    val selected = run { p.pick(bindings) }
    val x = selected?.length ?: 0
    val y = x + 1
    return y
}

fun v1(bindings: List<String>): Int {
    val selected = run { plainCall() }
    val x = selected + 1
    return x
}

fun v2(p: Prio<String>, bindings: List<String>): Int {
    val selected = bindings.let { p.pick(it) }
    val x = selected?.length ?: 0
    val y = x + 1
    return y
}

fun v3(p: Prio<String>, bindings: List<String>): String? {
    return run { p.pick(bindings) }
}

fun v4(p: Prio<String>, bindings: List<String>): Int {
    val selected = g2 { p.pick(bindings) }
    val x = selected?.length ?: 0
    val y = x + 1
    return y
}
