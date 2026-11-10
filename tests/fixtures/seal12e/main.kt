sealed class Shape

class Circle : Shape()

class Square : Shape()

fun label(s: Shape): String = when (s) {
    is Circle -> "circle"
    is Square -> "square"
}

fun main() {
    println(label(Circle()))
    println(label(Square()))
}
