fun maxValue(counts: Map<String, Int>): Int = counts.values.maxByOrNull { it }!!

fun main() {
    println(maxValue(mapOf("a" to 3, "b" to 7)))
}
