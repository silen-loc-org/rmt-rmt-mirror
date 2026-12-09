fun main() {
    val text = "one two three two"
    val n = 3
    println(text.split(" ").groupingBy { n * it.length }.eachCount())
}
