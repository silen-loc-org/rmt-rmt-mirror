// Row 15u48a: `maxByOrNull { it.value }` over an `Int` map, through a `Map` parameter (`checkcast Number; intValue`,
// an `int` local) and a `LinkedHashMap` (platform `Integer`, the erased `Comparable` local), as in fixture maxby15u48a.
fun <T> topCount(counts: Map<T, Int>): Pair<T, Int>? = counts.entries.maxByOrNull { it.value }?.let { Pair(it.key, it.value) }

fun maxKey(counts: Map<String, Int>): String? = counts.entries.maxByOrNull { it.value }?.key

fun maxKeyLinked(counts: LinkedHashMap<String, Int>): String? = counts.entries.maxByOrNull { it.value }?.key

fun main() {
    println(topCount(mapOf("x" to 1, "y" to 5)))
    println(topCount(emptyMap<String, Int>()))
    println(maxKey(mapOf("a" to 3, "b" to 2)))
    println(maxKeyLinked(linkedMapOf("z" to 26, "a" to 1)))
    println(maxKeyLinked(linkedMapOf()))
}
