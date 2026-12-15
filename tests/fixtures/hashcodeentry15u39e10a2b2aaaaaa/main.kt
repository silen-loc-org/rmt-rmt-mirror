fun entryHash(m: Map<String, Int>): Int {
    var total = 0
    for (e in m.entries) {
        total += e.value.hashCode()
    }
    return total
}

fun main() {
    val m = linkedMapOf("a" to 1, "b" to 2)
    println(entryHash(m))
}
