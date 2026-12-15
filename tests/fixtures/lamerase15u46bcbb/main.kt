fun <V> mk(m: Map<String, V>, f: (String) -> V): V = m.get("a") ?: f("a")

fun lang_delegate(): String {
    val values: Map<String, Any> = mapOf("a" to 1)
    val table = values.withDefault { "en" }
    return table.getValue("zz").toString()
}

fun main() {
    val values: Map<String, Any> = mapOf("a" to 1)
    val r = mk(values) { "en" }
    println(r)
    println(mk(values) { "fr" })
    println(lang_delegate())
}
