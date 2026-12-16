// Row 15u48abb: `maxByOrNull { it }!! + 1` over the `values` of a `LinkedHashMap<String, Int>` (a Java class receiver,
// platform `Integer`). kotlinc keeps the erased locals as `checkcast Integer; astore` and `checkcast Comparable; astore`.
// Fixture tests/pending/maxlhm15u48abb.
fun next(counts: LinkedHashMap<String, Int>): Int = counts.values.maxByOrNull { it }!! + 1

fun main() {
    println(next(linkedMapOf("a" to 3, "b" to 7)))
}
