fun a2(m: MutableMap<String, MutableSet<String>>, k: String): Set<String> {
    return m.getOrPut(k) { sortedSetOf() }
}

fun a7(): Set<String> {
    return run { sortedSetOf() }
}

fun a8(k: String): Set<String> {
    return run { sortedSetOf(k) }
}

fun main() {
    val m = HashMap<String, MutableSet<String>>()
    println(a2(m, "x").size)
    println(a2(m, "x").size)
    println(a7().size)
    println(a8("b").toList())
}
