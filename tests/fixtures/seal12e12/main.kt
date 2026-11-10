sealed class Shape

class Circle : Shape()

class Square : Shape()

fun f(p: Shape): String {
    val t = p
    return when (t) {
        is Circle -> "c"
        is Square -> "s"
    }
}

fun main() {
    println(f(Circle()))
    println(f(Square()))
}
