sealed class Shape {
    fun name(): String = "shape"
}

class Circle : Shape() {
    fun radius(): String = "r"
}

class Square : Shape()

fun show(s: Shape): String = s.name()

fun pick(p: Shape) {
    val t = p
    when (t) {
        is Circle -> println(t.radius())
        is Square -> println(show(t))
    }
}

fun main() {
    pick(Circle())
    pick(Square())
}
