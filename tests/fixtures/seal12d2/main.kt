sealed class Shape {
    fun label(): String = "shape"
}

sealed class Round : Shape() {
    fun kind(): String = "round"
}

class Circle : Round()

class Square : Shape()

fun main() {
    println(Circle().kind())
    println(Circle().label())
    println(Square().label())
}
