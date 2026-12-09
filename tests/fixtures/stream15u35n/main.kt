fun main() {
    val words = listOf("delta", "alpha", "charlie")
    val total = words.stream().mapToInt { it.length }.sum()
    println(total)
    println(words.stream().count())
}
