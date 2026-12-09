interface Shape { fun area(): Double }
class Sq(val s: Double) : Shape { override fun area() = s * s }
fun main() { val xs: List<Shape> = listOf(Sq(2.0), Sq(3.0)); println(xs.sumOf { it.area() }) }
