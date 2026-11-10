sealed class Shape

class Circle : Shape() {
    fun radius(): String = "r"
}

class Square : Shape()

fun show(s: Shape) {
    when (s) {
        is Circle -> println(s.radius())
        is Square -> println("square")
    }
}

fun main() {
    show(Circle())
    show(Square())
}
