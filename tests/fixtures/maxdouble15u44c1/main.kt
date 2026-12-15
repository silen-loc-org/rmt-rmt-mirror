interface Shape { fun area(): Double }
class Sq(val s: Double) : Shape { override fun area(): Double = s * s }
fun f(xs: List<Shape>): Shape? = xs.maxByOrNull { it.area() }
fun g(xs: List<Shape>): Shape? = xs.minByOrNull { it.area() }
fun h(xs: List<String>): String? = xs.maxByOrNull { it.length }
fun k(xs: List<String>): String? = xs.maxByOrNull { it.length.toLong() }
fun m(xs: List<String>): String? = xs.minByOrNull { it.length.toLong() }
fun main() {
    println(f(listOf(Sq(1.0), Sq(2.0))))
    println(g(listOf(Sq(1.0), Sq(2.0))))
    println(h(listOf("a", "bb")))
    println(k(listOf("a", "bb")))
    println(m(listOf("a", "bb")))
}
