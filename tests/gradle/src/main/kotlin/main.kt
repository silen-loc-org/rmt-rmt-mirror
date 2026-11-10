sealed class Shape

class Circle : Shape() {
    fun radius(): String = "r"
}

class Square : Shape()

fun describe(s: Shape): String = when (s) {
    is Circle -> s.radius()
    is Square -> "square"
}

fun main() {
    println(describe(Circle()))
    println(greet("gradle"))
    println(Counter().next())
}
