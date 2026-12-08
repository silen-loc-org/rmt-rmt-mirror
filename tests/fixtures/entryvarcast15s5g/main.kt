fun a(m: Map<String, String>) = m.filter { it.value.isEmpty() }
fun b(m: Map<String, String>) = m.filter { it.value.length > 2 }.map { it.value.length }
fun c(m: Map<String, String>) = m.entries.filter { it.value.length > 2 }.size
fun d(m: Map<String, String>) = m.entries.map { it.value.uppercase() }
fun main() {
    println(a(mapOf("a" to ""))); println(b(mapOf("a" to "xyz"))); println(c(mapOf("a" to "xyz"))); println(d(mapOf("a" to "x")))
}
