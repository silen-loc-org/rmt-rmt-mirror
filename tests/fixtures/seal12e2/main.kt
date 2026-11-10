sealed class Shape

class Circle : Shape()

class Square : Shape()

class Triangle : Shape()

fun sides(s: Shape): Int = when (s) {
    is Circle -> 0
    is Square -> 4
    else -> 3
}

fun main() {
    println(sides(Square()))
    println(sides(Triangle()))
}
