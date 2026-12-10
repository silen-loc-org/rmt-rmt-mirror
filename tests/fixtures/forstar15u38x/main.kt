// A `for` loop over a star-projected type (row 15u38x): the element is `Any?`, read as an `Object` with no
// `checkcast`. Lists, iterables, collections and mutable lists, with a null test, a call on the element and
// a loop with a `break`.
fun countNulls(items: List<*>): Int {
    var n = 0
    for (it in items) {
        if (it == null) n++
    }
    return n
}

fun show(items: Iterable<*>) {
    for (x in items) {
        println(x)
    }
}

fun describe(items: MutableList<*>): String {
    val out = StringBuilder()
    for (x in items) {
        out.append(x.toString()).append(';')
    }
    return out.toString()
}

fun firstNonNull(items: Collection<*>): Any? {
    for (x in items) {
        if (x != null) return x
    }
    return null
}

fun kinds(items: List<*>): List<String> {
    val out = ArrayList<String>()
    for (it in items) {
        val k = if (it == null) "null" else it::class.simpleName ?: "anon"
        out.add(k)
    }
    return out
}

fun untilNull(items: List<*>): Int {
    var seen = 0
    for (x in items) {
        if (x == null) break
        seen++
    }
    return seen
}

fun main() {
    val mixed: List<*> = listOf(1, "two", null)
    println(countNulls(mixed))
    show(mixed)
    println(describe(mutableListOf<Any?>(3, null)))
    println(firstNonNull(setOf<Any?>(null, 'c')))
    println(kinds(mixed))
    println(untilNull(mixed))
    println(untilNull(emptyList<String>()))
}
