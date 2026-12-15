data class R(val name: String?, val n: Int)

fun main() {
    val xs = listOf(R("b", 2), R("a", 1), R(null, 3))
    println(xs.sortedBy { it.name!!.lowercase() })
    println(xs.sortedBy { it.name })
    println(xs.sortedBy { it.n })
}
