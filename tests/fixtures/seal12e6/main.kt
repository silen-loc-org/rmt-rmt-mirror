sealed class Shape {
    fun name(): String = "shape"
}

class Circle : Shape()

fun f(s: Shape): String = s.name()

fun main() {
    println(f(Circle()))
}
