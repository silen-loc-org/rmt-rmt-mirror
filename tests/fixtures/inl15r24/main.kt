fun f(xs: List<String>): List<String> = xs.filter { it.isNotEmpty() }

fun main() {
    println(f(listOf("a", "")))
}
