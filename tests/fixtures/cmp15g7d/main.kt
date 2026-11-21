fun f(xs: List<String>): List<String> {
    return xs.sortedWith(compareBy(String.CASE_INSENSITIVE_ORDER) { it })
}

fun main() {
    println(f(listOf("b", "A")))
}
