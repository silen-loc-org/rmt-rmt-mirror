class Pair2(private val first: String) {
    private fun String.two(a: String, b: String?): String = this + a + b

    fun both(s: String): String = s.two(
        first,
        s.uppercase()
    )

    fun fold(xs: List<String>): String = xs.fold(first) { acc, x ->
        acc.two(
            x,
            acc.lowercase()
        )
    }
}

fun main() {
    println(Pair2("a").both("b"))
    println(Pair2("a").fold(listOf("c", "d")))
}
