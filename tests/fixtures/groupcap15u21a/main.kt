fun main() {
    val text = "one two three two"
    val prefix = "k"
    val counts = text.split(" ").groupingBy { prefix + it.length }.eachCount()
    println(counts)
}
