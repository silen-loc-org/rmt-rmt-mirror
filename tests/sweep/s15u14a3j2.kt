fun discarded(): Int {
    with(StringBuilder()) { append("a") }
    println(1)
    return 2
}

fun main() {
    with(StringBuilder()) { append("b") }
    println(discarded())
    with(StringBuilder()) { append("c") }
    println("x")
}
