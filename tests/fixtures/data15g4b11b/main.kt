data class E(val a: Long, val b: Boolean, val c: Char, val d: Float, val e: List<String>, val f: String)

fun main() {
    val x = E(1L, true, 'c', 2.5f, listOf("q"), "s")
    println(x)
    println(x.hashCode())
    println(x == x.copy())
}
