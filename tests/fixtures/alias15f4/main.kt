typealias Name = String

fun greet(s: Name): Name = "hi $s"

fun main() {
    println(greet("bo"))
}
