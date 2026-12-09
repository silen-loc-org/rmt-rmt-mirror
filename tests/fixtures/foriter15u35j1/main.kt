// `for (v in it)` over an `Iterator` value: the value is its own iterator (no `iterator()` call).
fun main() {
    val it: Iterator<Int> = listOf(4, 5).iterator()
    for (v in it) println(v)
    val words: Iterator<String> = listOf("a", "b").iterator()
    for (w in words) print(w)
    println()
}
