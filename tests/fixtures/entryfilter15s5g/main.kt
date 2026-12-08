fun f(m: Map<String, String>) = m.filter { it.value.length > 2 }

fun g(m: Map<String, String>) = m.entries.filter { it.value.length > 2 }

fun main() {
    println(f(mapOf("a" to "xy", "b" to "xyz")))
    println(g(mapOf("a" to "xy", "b" to "xyz")))
}
