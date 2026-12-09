sealed class Shape { abstract fun area(): Double }
class Sq(val s: Double) : Shape() { override fun area() = s * s }
class Circle(val r: Double) : Shape() { override fun area() = 3.0 * r * r }
fun fizz() { val sb = StringBuilder(); for (i in 1..15) sb.append(when { i % 15 == 0 -> "FB"; i % 3 == 0 -> "F"; i % 5 == 0 -> "B"; else -> i.toString() }).append(' '); println(sb.toString().trim()) }
fun shapes() { val xs: List<Shape> = listOf(Sq(2.0), Circle(1.0)); for (x in xs) println(when (x) { is Sq -> "sq ${x.area()}"; is Circle -> "c ${x.area()}" }) }
fun word(n: Int) {
    println(when (n) {
        1 -> "a"
        else -> "b"
    })
}
fun main() { fizz(); shapes(); word(1); word(2) }
