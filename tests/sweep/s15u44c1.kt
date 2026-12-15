// maxByOrNull / minByOrNull with a Double, Long and Int selector: the inlined compareTo of two boxed Doubles.
interface Shape {
    fun area(): Double
}

class Sq(val s: Double) : Shape {
    override fun area(): Double = s * s
}

class Rect(val w: Double, val h: Double) : Shape {
    override fun area(): Double = w * h
}

fun biggest(xs: List<Shape>): Shape? = xs.maxByOrNull { it.area() }

fun smallest(xs: List<Shape>): Shape? = xs.minByOrNull { it.area() }

fun longest(xs: List<String>): String? = xs.maxByOrNull { it.length.toLong() }

fun shortest(xs: List<String>): String? = xs.minByOrNull { it.length.toLong() }

fun main() {
    val shapes = listOf(Sq(1.0), Rect(2.0, 3.5), Sq(0.5), Rect(0.25, 4.0))
    println(biggest(shapes)?.area())
    println(smallest(shapes)?.area())
    println(biggest(emptyList())?.area())
    println(smallest(listOf(Sq(2.0)))?.area())
    println(longest(listOf("a", "bbb", "cc")))
    println(shortest(listOf("aaa", "b", "cc")))
    println(listOf(3, 1, 2).maxByOrNull { it.toDouble() / 2 })
}
