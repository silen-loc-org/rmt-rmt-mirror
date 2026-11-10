sealed class Shape {
    fun name(): String = "shape"
}

class Circle : Shape()

class Square : Shape()

fun f(s: Shape): String = s.name()

fun g(s: Shape): String = f(s)

class Box {
    fun area(s: Shape): Int = when (s) {
        is Circle -> 1
        is Square -> 2
    }
}

fun main() {
    println(g(Circle()))
    println(Box().area(Square()))
}
