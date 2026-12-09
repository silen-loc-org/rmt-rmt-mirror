class P(val priority: Int)

fun m(ps: List<P>): Int = ps.minOf { it.priority + 1 }

fun c(s: String?): String = s?.let { it + "a" }?.let { it + "b" } ?: "x"

fun main() {
    println(m(listOf(P(1))))
    println(c("q"))
}
