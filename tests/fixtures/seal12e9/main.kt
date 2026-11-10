open class Shape

class Circle : Shape()

fun f(s: Shape): String = when (s) {
    is Circle -> "c"
    else -> "o"
}

fun main() {
    println(f(Circle()))
    println(f(Shape()))
}
