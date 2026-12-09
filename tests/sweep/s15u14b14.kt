sealed class Shape
class Sq(val s: Double) : Shape()
class Circle(val r: Double) : Shape()
fun one(x: Shape) { println(when (x) { is Sq -> "sq"; is Circle -> "c" }) }
fun split(n: Int) {
    println(when (n) {
        1 -> "a"
        else -> "b"
    })
}
fun pick(n: Int) { println(when { n > 1 -> "big"; else -> "small" }) }
fun main() { one(Sq(1.0)); one(Circle(1.0)); split(1); split(2); pick(3); pick(0) }
