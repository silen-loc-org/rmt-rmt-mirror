fun main() {
    val words = listOf("a", "bb", "a", "ccc", "bb", "a")
    val counts = words.groupingBy { it.length }.eachCount()
    println(counts)
    println(words.groupingBy { it.uppercase() }.eachCount().toSortedMap())
}
