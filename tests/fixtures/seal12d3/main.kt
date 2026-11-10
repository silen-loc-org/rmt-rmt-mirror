sealed class Shape {
    open fun name(): String = "shape"
}

class Circle : Shape() {
    override fun name(): String = "circle"
}

fun main() {
    println(Circle().name())
}
