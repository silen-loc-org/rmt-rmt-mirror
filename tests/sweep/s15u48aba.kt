// Row 15u48aba: `val m = ...maxByOrNull { it }!!` over an `Int` value collection, stored then returned (store form of
// row 15u48ab). kotlinc marks the caller's line at the `dup` of `!!`, not after `intValue`.
fun maxValue(counts: Map<String, Int>): Int {
    val m = counts.values.maxByOrNull { it }!!
    return m
}

fun main() {
    println(maxValue(mapOf("a" to 3, "b" to 7)))
    println(maxValue(mapOf("x" to -2, "y" to -9)))
}
