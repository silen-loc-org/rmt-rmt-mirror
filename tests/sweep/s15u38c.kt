// A library inline comparator copy over Map.Entry: the copy lists no Map$Entry InnerClasses entry, the class does.
fun main() {
    val m = mapOf("b" to 2, "a" to 2, "c" to 1)
    val top = m.entries
        .sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
        .map { it.key }
    println(top)
    println(m.entries.sortedWith(compareByDescending<Map.Entry<String, Int>> { it.key }).map { it.value })
}
