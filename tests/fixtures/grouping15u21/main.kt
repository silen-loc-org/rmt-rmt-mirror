fun main() {
    val text = "one two three two"
    val counts = text.split(" ").groupingBy { it }.eachCount()
    println(counts)
}
