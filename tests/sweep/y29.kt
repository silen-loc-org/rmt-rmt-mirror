// Maps: getOrPut, withDefault, mapValues, filterKeys, entry destructuring, and ordering.
fun main() {
    val index = HashMap<Char, MutableList<String>>()
    for (w in listOf("apple", "avocado", "banana", "blueberry", "cherry")) {
        index.getOrPut(w[0]) { mutableListOf() }.add(w)
    }
    println(index)
    val lengths = mapOf("a" to 1, "b" to 2, "c" to 3).withDefault { 0 }
    println(lengths.getValue("b") + lengths.getValue("zzz"))
    println(lengths.getValue("c"))
    val scaled = lengths.mapValues { (_, v) -> v * 10 }
    println(scaled)
    println(scaled.filterKeys { it != "a" })
    println(scaled.filter { it.value > 15 }.keys)
    val ordered = linkedMapOf("z" to 26, "a" to 1, "m" to 13)
    println(ordered.keys.toList())
    println(ordered.toSortedMap().firstKey())
    for ((k, v) in ordered) print("$k$v ")
    println()
    println(ordered.entries.maxByOrNull { it.value }?.key)
    val inverted = ordered.entries.associate { (k, v) -> v to k }
    println(inverted[13])
    val merged = ordered + mapOf("a" to 100, "q" to 17)
    println(merged)
    val counts = mutableMapOf<String, Int>()
    listOf("x", "y", "x").forEach { counts[it] = counts.getOrDefault(it, 0) + 1 }
    println(counts)
    counts.remove("y")
    println(counts.containsKey("y"))
    println(counts.getOrElse("missing") { -1 })
    val nested = mapOf("outer" to mapOf("inner" to listOf(1, 2)))
    println(nested["outer"]?.get("inner")?.sum())
    println(nested.entries.single().value.keys)
}
