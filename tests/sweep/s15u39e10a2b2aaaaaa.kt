fun entryHash(m: Map<String, Int>): Int {
    var total = 0
    for (e in m.entries) {
        total += e.value.hashCode()
    }
    return total
}

fun lambdaHashes(m: Map<String, Long>): List<Int> = m.entries.map { it.value.hashCode() }

fun main() {
    val m = linkedMapOf("a" to 1, "b" to 2)
    println(entryHash(m))
    println(lambdaHashes(linkedMapOf("x" to 5L, "y" to 7L)))
}
