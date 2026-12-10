fun main() {
    val m = mapOf("b" to 2, "a" to 2, "c" to 1)
    val top = m.entries
        .sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
        .map { it.key }
    println(top)
}
