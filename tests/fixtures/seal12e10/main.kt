sealed class Shape

class Circle : Shape()

class Square : Shape()

fun f(s: Shape) {
    when (s) {
        is Circle -> {
            val a = "a"
            println(a)
        }
        is Square -> println("s")
    }
    val x = "after"
    println(x)
}

fun main() {
    f(Circle())
    f(Square())
}
