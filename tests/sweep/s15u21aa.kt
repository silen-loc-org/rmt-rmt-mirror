fun main() {
    val text = "one two three two"
    val prefix = "k"
    println(text.split(" ").groupingBy { prefix + it.length }.eachCount())
    val tag = "t"
    println(text.split(" ").groupingBy { tag + it.uppercase() }.eachCount())
}
