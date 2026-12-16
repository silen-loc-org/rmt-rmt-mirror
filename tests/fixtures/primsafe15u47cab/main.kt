class Tri(val a: Double) { fun area(): Double = a }
class Box(val n: Long) { fun get(): Long = n }
fun largest(n: Int): Tri? = if (n > 0) Tri(2.5) else null
fun boxed(n: Int): Box? = if (n > 0) Box(7L) else null
fun main() {
    println(largest(1)?.area()?.toInt())
    println(largest(0)?.area()?.toInt())
    println(boxed(1)?.get()?.toInt())
    println(boxed(0)?.get()?.toInt())
}
