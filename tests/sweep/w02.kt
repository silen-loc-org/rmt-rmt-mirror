sealed class Shape { abstract fun area(): Double }
class Sq(val s: Double) : Shape() { override fun area() = s * s }
class Circle(val r: Double) : Shape() { override fun area() = 3.0 * r * r }
fun main() { val xs: List<Shape> = listOf(Sq(2.0), Circle(1.0)); for (x in xs) println(when (x) { is Sq -> "sq ${x.area()}"; is Circle -> "c ${x.area()}" }) }
