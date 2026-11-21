fun f(xs: List<String>): List<String> = xs.sortedByDescending { it.length }

fun main() {
    println(f(listOf("a", "bbb", "cc")))
}
