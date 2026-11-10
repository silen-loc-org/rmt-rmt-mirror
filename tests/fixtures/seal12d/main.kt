sealed class Shape {
    fun name(): String = "shape"
}

class Circle : Shape()

class Square : Shape()

fun main() {
    println(Circle().name())
    println(Square().name())
}
