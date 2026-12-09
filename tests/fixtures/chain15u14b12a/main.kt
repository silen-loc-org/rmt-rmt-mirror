fun flat(m: Map<String, List<Int>>): List<Int> = m.entries.flatMap { it.value }

fun main() {
    println(flat(mapOf("a" to listOf(1, 2), "b" to listOf(3))))
}
