sealed class Shape

class Circle : Shape()

class Square : Shape()

fun f(s: Shape): Int {
    when (s) {
        is Circle -> return 1
        is Square -> return 2
    }
}

fun main() {
    println(f(Square()))
}
