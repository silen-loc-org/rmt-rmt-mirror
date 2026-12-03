package probe

sealed interface Shape {
    class Circle(val r: Int) : Shape
    class Square(val side: Int) : Shape
}

fun radius(s: Shape): Int = (s as Shape.Circle).r

fun side(s: Shape): Int = if (s is Shape.Square) s.side else 0

fun main() {
    println(side(Shape.Square(2)))
}
