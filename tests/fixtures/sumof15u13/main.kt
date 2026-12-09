interface Shape { fun area(): Double }
class Sq(val s: Double) : Shape { override fun area() = s * s }
fun main() {
    val xs: List<Shape> = listOf(Sq(2.0), Sq(3.0))
    println(xs.sumOf { it.area() })
    val ys = listOf(1, 2, 3)
    println(ys.sumOf { it.toLong() })
    println(ys.sumOf { it.toDouble() })
    println(listOf(1.0, 2.0).sumOf { it * 2.0 })
}
