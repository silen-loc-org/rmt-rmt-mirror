sealed class Shape

sealed class Round : Shape()

class Circle : Round()

class Square : Shape()

fun f(s: Shape): String = when (s) {
    is Round -> "round"
    is Square -> "square"
}

fun g(r: Round): String = when (r) {
    is Circle -> "circle"
}

fun main() {
    println(f(Circle()))
    println(f(Square()))
    println(g(Circle()))
}
