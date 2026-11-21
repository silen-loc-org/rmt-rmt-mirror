fun f(xs: List<String>): List<String> {
    val a = xs.sortedByDescending { it.length }
    return a
}

fun main() {
    println(f(listOf("a", "bbb", "cc")))
}
