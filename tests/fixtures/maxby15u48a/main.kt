fun <T> topCount(counts: Map<T, Int>): Pair<T, Int>? = counts.entries.maxByOrNull { it.value }?.let { Pair(it.key, it.value) }

fun maxKey(counts: Map<String, Int>): String? = counts.entries.maxByOrNull { it.value }?.key

fun maxKeyLinked(counts: LinkedHashMap<String, Int>): String? = counts.entries.maxByOrNull { it.value }?.key

fun main() {
    println(topCount(mapOf("x" to 1, "y" to 5)))
    println(topCount(emptyMap<String, Int>()))
    println(maxKey(mapOf("a" to 3, "b" to 2)))
    println(maxKeyLinked(linkedMapOf("z" to 26, "a" to 1)))
}
