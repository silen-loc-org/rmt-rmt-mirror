// Destructured `for` over a SortedMap (from toSortedMap), a NavigableMap and a TreeMap with reference values.
fun report(bySensor: Map<String, List<Int>>): String {
    val out = StringBuilder()
    for ((s, vs) in bySensor.toSortedMap()) {
        out.append("$s:${vs.size};")
    }
    return out.toString()
}

fun names(m: java.util.SortedMap<String, String>): Int {
    var n = 0
    for ((k, v) in m) n += k.length + v.length
    return n
}

fun lists(m: java.util.NavigableMap<String, List<Int>>): Int {
    var n = 0
    for ((k, v) in m) n += k.length * v.size
    return n
}

fun main() {
    println(report(mapOf("b" to listOf(1, 2), "a" to listOf(3))))
    val t = java.util.TreeMap<String, String>()
    t.put("x", "yy")
    t.put("w", "z")
    println(names(t))
    val u = java.util.TreeMap<String, List<Int>>()
    u.put("ab", listOf(1, 2, 3))
    println(lists(u))
}
