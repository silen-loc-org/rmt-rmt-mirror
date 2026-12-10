// A sealed class with a nested subclass: the synthetic `DefaultConstructorMarker` constructor comes after the methods, and the inherited interface default `describe` bridge comes before it.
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
}

fun main() {
    val c = Shape.Circle(2.0)
    println(c.describe())
    println(c.area())
}
