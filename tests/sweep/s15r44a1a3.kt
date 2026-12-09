// Map delegates (row 15r44a1a3): a `val` and `var` of a `Map` or `MutableMap` held in a constructor
// parameter, read and written through the map, with `String`, `Int` and `Long` properties.
class Config(source: Map<String, Any?>, sink: MutableMap<String, Any?>) {
    val host: String by source
    val port: Int by source
    val ratio: Long by source
    var label: String by sink
    var count: Int by sink
    var total: Long by sink
}

class Pair2(store: MutableMap<String, Any?>) {
    var first: Int by store
}

fun main() {
    val sink = mutableMapOf<String, Any?>("label" to "a", "count" to 1, "total" to 2L)
    val c = Config(mapOf("host" to "localhost", "port" to 8080, "ratio" to 3L), sink)
    println("${c.host}:${c.port} ${c.ratio}")
    c.label = "b"
    c.count = c.count + 4
    c.total = c.total * 10
    println("${c.label} ${c.count} ${c.total} $sink")
    val p = Pair2(mutableMapOf<String, Any?>("first" to 5))
    p.first = 9
    println(p.first)
}
