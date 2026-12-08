class Prio<Range>(val ranges: List<Range>)

inline fun <Range, Option : Any> Prio<Range>.pick(offered: List<Option>): Option? {
    return if (offered.size > ranges.size) offered[0] else null
}

fun c(p: Prio<String>?, bindings: List<String>): String? = p?.pick(bindings)

fun main() {
    println(c(null, listOf("a")))
    println(c(Prio(listOf()), listOf("a")))
}
