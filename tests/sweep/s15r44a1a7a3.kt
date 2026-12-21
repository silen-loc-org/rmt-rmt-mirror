// Top-level `Map` delegates (row 15r44a1a7a3): `by map` and `by` a top-level map property, `val` and `var`, private and
// public, with a `Long` and a `String` value, and a map read and written from another function.
val defaults: MutableMap<String, Any?> = mutableMapOf("label" to "x", "tag" to "t")
var label: String by defaults
var tag: String by defaults
val limit: Long by mapOf("limit" to 9L)
private var hits: Int by mutableMapOf<String, Int>("hits" to 0)
private val config = mapOf("width" to 80)
val width: Int by config

fun bump() {
    hits = hits + 1
    label = label + "!"
}

fun main() {
    println(label)
    println(tag)
    bump()
    bump()
    println(label)
    println(hits)
    println(limit)
    println(width)
    tag = "u"
    println(defaults["tag"])
}
