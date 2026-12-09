open class Shape
class Circle : Shape()
fun main() {
    val a: Number = 3.7
    println(a.toInt())
    val b: Number = 9L
    println(b.toInt())
    println(b.toDouble())
    val c: Number = 2.5f
    println(c.toDouble())
    println(c.toLong())
    val s = Circle()
    println(s is Circle)
    println(s is Shape)
    println(Circle() is Circle)
}
