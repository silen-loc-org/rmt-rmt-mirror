fun main() {
    val xs = listOf("a", "b")
    println(xs.joinToString { it })
    println(xs.joinToString(separator = "-") { x -> x.uppercase() })
}
