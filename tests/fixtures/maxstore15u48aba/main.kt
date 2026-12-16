fun maxValue(counts: Map<String, Int>): Int {
    val m = counts.values.maxByOrNull { it }!!
    return m
}

fun main() {
    println(maxValue(mapOf("a" to 3, "b" to 7)))
}
