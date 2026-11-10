sealed class Round

class Ball : Round()

sealed class Shape

class Circle : Shape()

class Square : Shape()

fun f(r: Round): String = when (r) {
    is Ball -> "ball"
}

fun show(s: Shape) {
    when (s) {
        is Circle -> println("circle")
        else -> println("other")
    }
}

fun main() {
    println(f(Ball()))
    show(Circle())
    show(Square())
}
