// A sealed hierarchy with an interface default method and an object subclass: the marker constructor is the class's last method.
interface Named {
    val name: String
    fun describe(): String = "named $name"
}

sealed class Shape : Named {
    abstract fun area(): Double

    class Circle(val r: Double) : Shape() {
        override val name = "circle"
        override fun area(): Double = 3.0 * r * r
    }

    object Dot : Shape() {
        override val name = "dot"
        override fun area(): Double = 0.0
    }
}

fun main() {
    val shapes: List<Shape> = listOf(Shape.Circle(1.0), Shape.Dot)
    for (s in shapes) println("${s.describe()} ${s.area()}")
}
