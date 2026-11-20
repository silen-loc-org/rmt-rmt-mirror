private abstract class Shape(val scale: Int) {
    abstract fun area(): Int

    fun scaled(): Int = area() * scale
}

object Shapes {
    private fun square(n: Int): Shape = object : Shape(n) {
        override fun area(): Int = scale * scale
    }

    fun run(n: Int): Int = square(n).scaled()
}

fun main() {
    println(Shapes.run(3))
}
