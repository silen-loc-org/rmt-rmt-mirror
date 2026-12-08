fun has(xs: List<String>): Boolean = xs.firstOrNull { it.isEmpty() } == null

fun main() {
    println(has(listOf("a")))
}
