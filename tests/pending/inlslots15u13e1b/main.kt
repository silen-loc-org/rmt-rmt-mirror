fun main() {
    val xs = listOf(1, 2, 3)
    val total: Long = xs.fold(0L) { acc, x -> acc + x }
    println(total)
    val text = xs.fold("") { acc, x -> acc + x }
    println(text)
}
