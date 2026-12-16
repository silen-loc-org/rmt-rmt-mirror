// Destructured lambda parameters over Map entries: a Java-platform map (`linkedMapOf`) and a Kotlin `Map` typed value.
fun main() {
    val ordered = linkedMapOf("z" to 26, "a" to 1, "m" to 13)
    val inverted = ordered.entries.associate { (k, v) -> v to k }
    println(inverted[13])
    val firsts = ordered.entries.map { (k, v) -> v }
    println(firsts)
    val typed: Map<String, Int> = mapOf("q" to 5, "w" to 9)
    println(typed.entries.associate { (k, v) -> v to k })
    println(typed.entries.map { (k, v) -> "$k=$v" })
}
