// A `for` loop over a star-projected `Map` (row 15u38x1): the element is the `Map.Entry`, its components are `Any?`
// (`getKey`, `getValue`, no `checkcast`), and the entry itself is a `Map.Entry` local.
fun countEntries(m: Map<*, *>): Int {
    var n = 0
    for ((k, v) in m) {
        if (k != null && v == null) n++
    }
    return n
}

fun render(m: Map<*, *>): String {
    val out = StringBuilder()
    for (e in m) {
        out.append(e.key).append('=').append(e.value).append(';')
    }
    return out.toString()
}

fun showAll(m: Map<*, *>) {
    for ((k, v) in m) {
        println("$k=$v")
    }
}

fun entriesBeforeNullKey(m: MutableMap<*, *>): Int {
    var seen = 0
    for ((k, _) in m) {
        if (k == null) break
        seen++
    }
    return seen
}

fun stringKeys(m: Map<String, *>): Int {
    var n = 0
    for ((k, v) in m) {
        if (k.isNotEmpty() && v != null) n++
    }
    return n
}

fun main() {
    val m = mapOf<Any?, Any?>("a" to 1, null to null, "b" to "two")
    println(countEntries(m))
    println(render(m))
    showAll(m)
    println(entriesBeforeNullKey(mutableMapOf<Any?, Any?>("x" to 1, null to 2)))
    println(stringKeys(mapOf("a" to 1, "" to null)))
}
