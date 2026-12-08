fun nonEmpty(values: Map<String, String>): Map<String, String> =
    values.filter { it.value.length > 0 }

fun valueLength(e: Map.Entry<String, String>) = e.value.length

fun countKeys(m: Map<String, String>) = m.count { it.key.length > 1 }

fun main() {
    println(nonEmpty(mapOf("a" to "", "b" to "x")))
    println(valueLength(mapOf("a" to "xyz").entries.first()))
    println(countKeys(mapOf("ab" to "", "b" to "x")))
}
