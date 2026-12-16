// A destructured lambda parameter over a Java-platform map's entries: `LinkedHashMap.entries` is a platform
// element, so kotlinc checks the entry and each component and keeps the `Int` value boxed.
fun main() {
    val ordered = linkedMapOf("z" to 26, "a" to 1, "m" to 13)
    val inverted = ordered.entries.associate { (k, v) -> v to k }
    println(inverted[13])
    val firsts = ordered.entries.map { (k, v) -> v }
    println(firsts)
}
