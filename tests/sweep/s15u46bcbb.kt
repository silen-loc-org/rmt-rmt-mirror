fun <V> mk(m: Map<String, V>, f: (String) -> V): V = m.get("a") ?: f("a")

fun <V> pick(m: Map<String, V>, f: (String) -> V): V = m.get("b") ?: f("b")

fun main() {
    val values: Map<String, Any> = mapOf("a" to 1)
    val r = mk(values) { "en" }
    println(r)
    println(mk(values) { "fr" })
    println(pick(values) { it + "!" })
    val table = values.withDefault { "en" }
    println(table.getValue("zz"))
    println(table.getValue("a"))
    val nums: Map<String, Number> = mapOf("a" to 2)
    println(mk(nums) { 3 })
    println(pick(nums) { 4.5 })
}
