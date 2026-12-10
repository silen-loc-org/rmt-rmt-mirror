// Row 15u38x1: a `for` loop over a star-projected `Map` (the element is the entry, its type is `Map.Entry<*, *>`).
fun keys(m: Map<*, *>): Int {
    var n = 0
    for ((k, v) in m) {
        if (k != null && v == null) n++
    }
    return n
}

fun main() {
    println(keys(mapOf<Any?, Any?>("a" to 1, null to null)))
}
