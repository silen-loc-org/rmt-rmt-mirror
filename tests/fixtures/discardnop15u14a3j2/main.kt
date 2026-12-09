fun main() {
    with(StringBuilder()) { append("a") }
    println(1)
}

fun other() {
    with(StringBuilder()) { append("b") }
    println("x")
}
