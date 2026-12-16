// Row 15u48ab: `maxByOrNull { it }!!` over an `Int` value collection (erased `R` read as `Int`: `dup; checkNotNull;`
// `checkcast Number; intValue`), through a `Map` parameter, as in fixture maxval15u48ab. The store form (`val m = ...!!`)
// is row 15u48aba.
fun maxValue(counts: Map<String, Int>): Int = counts.values.maxByOrNull { it }!!

fun main() {
    println(maxValue(mapOf("a" to 3, "b" to 7)))
}
